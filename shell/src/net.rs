// Network and Bluetooth for popups: Wi-Fi through iwd or NetworkManager, Bluetooth through BlueZ.

use crate::app::Msg;
use calloop::channel::Sender;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

#[derive(Clone, Default, Debug)]
pub struct WifiNet {
    pub ssid: String,
    pub signal: u8,
    pub secure: bool,
    pub active: bool,
    pub known: bool,
    /// тип сети iwd: open, psk или 8021x
    pub sec: String,
    /// объект Network и Station de iwd
    pub path: String,
    pub device: String,
    pub backend: String,
}

fn parse_wifi_qr(text: &str) -> Option<(String, Option<String>)> {
    let body = text.strip_prefix("WIFI:")?;
    let mut fields = HashMap::new();
    let (mut key, mut value, mut after_colon, mut escaped) = (String::new(), String::new(), false, false);
    let mut entries = Vec::new();
    for ch in body.chars() {
        if escaped {
            if ch.is_control() {
                return None;
            }
            if after_colon { value.push(ch) } else { key.push(ch) }
            escaped = false;
        } else {
            match ch {
                '\\' => escaped = true,
                ';' => {
                    if after_colon && !key.is_empty() {
                        entries.push((std::mem::take(&mut key), std::mem::take(&mut value)));
                    }
                    after_colon = false;
                }
                ':' if !after_colon => after_colon = true,
                _ if after_colon => value.push(ch),
                _ => key.push(ch),
            }
        }
    }
    if escaped {
        return None;
    }
    if after_colon && !key.is_empty() {
        entries.push((key, value));
    }
    fields.extend(entries);
    let ssid = fields.get("S")?.clone();
    if ssid.is_empty() || ssid.len() > 32 || ssid.chars().any(char::is_control) {
        return None;
    }
    let kind = fields.get("T")?.to_ascii_lowercase();
    let pass = fields.get("P").cloned().filter(|pass| !pass.is_empty());
    if pass.as_ref().is_some_and(|pass| pass.chars().any(char::is_control)) {
        return None;
    }
    match kind.as_str() {
        "nopass" if pass.is_none() => Some((ssid, None)),
        "wpa" | "wpa2" | "wpa3" | "sae" => {
            let pass = pass?;
            if !valid_wpa_passphrase(&pass) {
                return None;
            }
            Some((ssid, Some(pass)))
        }
        _ => None,
    }
}

fn valid_wpa_passphrase(pass: &str) -> bool {
    (pass.is_ascii() && (8..=63).contains(&pass.len()))
        || (pass.len() == 64 && pass.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[derive(Clone, Default, Debug)]
pub struct NetState {
    pub loaded: bool,
    pub wifi_present: bool,
    pub wifi_on: bool,
    pub backend: String,
    pub nets: Vec<WifiNet>,
    pub active: Vec<(String, String, String)>,
    pub busy: bool,
    pub msg: String,
    /// сети не хватило пароля: всплывашка открывает под ней поле
    pub ask: String,
}

const IWD: &str = "net.connman.iwd";
const IWD_ROOT: &str = "/net/connman/iwd";
const IWD_STATION: &str = "net.connman.iwd.Station";
const IWD_DEVICE: &str = "net.connman.iwd.Device";
const IWD_NETWORK: &str = "net.connman.iwd.Network";
const IWD_AGENT: &str = "/net/connman/iwd/aspire_agent";

fn prop_bool(props: &HashMap<String, OwnedValue>, name: &str) -> bool {
    matches!(props.get(name).map(|v| &**v), Some(Value::Bool(true)))
}

fn prop_string(props: &HashMap<String, OwnedValue>, name: &str) -> String {
    match props.get(name).map(|v| &**v) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn prop_path(props: &HashMap<String, OwnedValue>, name: &str) -> String {
    match props.get(name).map(|v| &**v) {
        Some(Value::ObjectPath(path)) => path.to_string(),
        _ => String::new(),
    }
}

fn iwd_objects() -> Option<(Connection, Objects)> {
    let c = system()?;
    let p = Proxy::new(&c, IWD, "/", "org.freedesktop.DBus.ObjectManager").ok()?;
    let m = p.call_method("GetManagedObjects", &()).ok()?;
    Some((c, m.body().deserialize().ok()?))
}

fn signal_percent(signal: i16) -> u8 {
    let signal = i32::from(signal);
    ((signal + 10_000) / 100).clamp(0, 100) as u8
}

fn security_label(kind: &str) -> String {
    match kind {
        "psk" => "WPA".into(),
        "8021x" => "802.1X".into(),
        "open" => String::new(),
        other => other.to_string(),
    }
}

pub fn query_wifi(rescan: bool) -> NetState {
    let preference = crate::config::Settings::load().network_backend;
    let objects = iwd_objects();
    let (iwd_device, iwd_station) = objects.as_ref().map_or((false, false), |(_, objects)| {
        (
            objects.values().any(|interfaces| interfaces.contains_key(IWD_DEVICE)),
            objects.values().any(|interfaces| interfaces.contains_key(IWD_STATION)),
        )
    });
    let nm = nm_available();
    let backend = select_wifi_backend(&preference, iwd_device, iwd_station, nm);
    match backend {
        "iwd" => query_iwd(rescan),
        "networkmanager" => query_nm(rescan),
        _ => NetState { loaded: true, msg: crate::tf!("не найден iwd или NetworkManager", "neither iwd nor NetworkManager is available", "iwd nem NetworkManager estão disponíveis"), ..Default::default() },
    }
}

fn select_wifi_backend(preference: &str, iwd_device: bool, iwd_station: bool, nm: bool) -> &'static str {
    let iwd = iwd_device || iwd_station;
    match preference {
        "iwd" if iwd => "iwd",
        "networkmanager" if nm => "networkmanager",
        "auto" if iwd => "iwd",
        _ if nm => "networkmanager",
        _ if iwd => "iwd",
        _ => "none",
    }
}

fn query_iwd(rescan: bool) -> NetState {
    let mut s = NetState { loaded: true, ..Default::default() };
    let Some((c, mut objects)) = iwd_objects() else {
        s.msg = crate::tf!("iwd не доступен через D-Bus", "iwd is not available on D-Bus", "iwd não está disponível no D-Bus");
        return s;
    };
    s.backend = "iwd".into();
    s.wifi_present = true;
    let mut stations = Vec::new();
    for (path, interfaces) in &objects {
        let Some(device) = interfaces.get(IWD_DEVICE) else { continue };
        if !interfaces.contains_key(IWD_STATION) { continue }
        let powered = prop_bool(device, "Powered");
        s.wifi_on |= powered;
        let name = prop_string(device, "Name");
        stations.push((path.to_string(), if name.is_empty() { path.to_string() } else { name }, powered));
    }
    if rescan && s.wifi_on {
        for (path, _, powered) in &stations {
            if !powered { continue }
            if let Ok(p) = Proxy::new(&c, IWD, path.as_str(), IWD_STATION) {
                let _ = p.call_method("Scan", &());
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        if let Some((_, refreshed)) = iwd_objects() {
            objects = refreshed;
        }
    }
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    if s.wifi_on {
        for (station_path, device_name, _) in stations.iter().filter(|(_, _, powered)| *powered) {
            let Ok(station) = Proxy::new(&c, IWD, station_path.as_str(), IWD_STATION) else { continue };
            let Ok(ordered) = station.call::<_, (), Vec<(OwnedObjectPath, i16)>>("GetOrderedNetworks", &()) else { continue };
            for (network_path, signal) in ordered {
                let Some((_, interfaces)) = objects.iter().find(|(path, _)| path.as_str() == network_path.as_str()) else { continue };
                let Some(network) = interfaces.get(IWD_NETWORK) else { continue };
                let ssid = prop_string(network, "Name");
                let kind = prop_string(network, "Type");
                if ssid.is_empty() { continue }
                let known_path = prop_path(network, "KnownNetwork");
                let active = prop_bool(network, "Connected");
                let net = WifiNet {
                    ssid: ssid.clone(),
                    signal: signal_percent(signal),
                    secure: kind != "open",
                    active,
                    known: !known_path.is_empty() && known_path != "/",
                    sec: security_label(&kind),
                    path: network_path.to_string(),
                    device: station_path.clone(),
                    backend: "iwd".into(),
                };
                if active {
                    s.active.push((ssid.clone(), "wi-fi".into(), device_name.clone()));
                }
                let key = (ssid, kind);
                if let Some(&i) = seen.get(&key) {
                    if net.signal > s.nets[i].signal || net.active {
                        s.nets[i] = net;
                    }
                } else {
                    seen.insert(key, s.nets.len());
                    s.nets.push(net);
                }
            }
        }
    }
    s.nets.sort_by(|a, b| b.active.cmp(&a.active).then(b.known.cmp(&a.known)).then(b.signal.cmp(&a.signal)));
    s.nets.truncate(16);
    s
}

fn nm_available() -> bool {
    std::process::Command::new("nmcli").args(["-t", "-f", "WIFI", "general"]).output().is_ok_and(|out| out.status.success())
}

fn nm_output(args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("nmcli").args(args).output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if error.is_empty() { format!("nmcli exited with {}", output.status) } else { error })
    }
}

fn nm_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next().unwrap_or('\\') {
                ':' => field.push(':'),
                '\\' => field.push('\\'),
                'n' => field.push('\n'),
                'r' => field.push('\r'),
                't' => field.push('\t'),
                other => { field.push('\\'); field.push(other); }
            },
            ':' => fields.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    fields.push(field);
    fields
}

fn wifi_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(ch, '\\' | ';' | ',' | ':' | '"') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

fn wifi_qr_payload(ssid: &str, key_mgmt: &str, password: Option<&str>) -> Result<String, String> {
    if ssid.is_empty() || ssid.len() > 32 || ssid.chars().any(char::is_control) {
        return Err(crate::tf!("имя сети нельзя поместить в QR", "SSID cannot be encoded in a Wi-Fi QR", "el nombre de la red no se puede codificar en el QR").to_string());
    }
    let kind = key_mgmt.to_ascii_lowercase();
    let ssid = wifi_escape(ssid);
    match (kind.as_str(), password.filter(|password| !password.is_empty())) {
        ("" | "none", None) => Ok(format!("WIFI:T:nopass;S:{ssid};;")),
        ("wpa-psk" | "sae" | "wpa-psk-sae", Some(password)) if valid_wpa_passphrase(password) && !password.chars().any(char::is_control) => {
            Ok(format!("WIFI:T:WPA;S:{ssid};P:{};;", wifi_escape(password)))
        }
        ("wpa-psk" | "sae" | "wpa-psk-sae", _) => Err(crate::tf!("no se pudo leer una contraseña WPA compatible", "could not read a supported WPA passphrase", "não foi possível ler uma senha WPA compatível").to_string()),
        _ => Err(crate::tf!("tipo de seguridad no compatible para compartir", "this Wi-Fi security type cannot be shared as a QR", "este tipo de segurança Wi-Fi não pode ser compartilhado por QR").to_string()),
    }
}

fn nm_wifi_credentials() -> Result<(String, String, WifiSecret), String> {
    let active = nm_output(&["-t", "--escape", "yes", "-f", "NAME,TYPE", "connection", "show", "--active"])?;
    let profile = active.lines().map(nm_fields).find_map(|row| {
        (row.len() >= 2 && row[1] == "802-11-wireless").then(|| row[0].clone())
    }).ok_or_else(|| crate::tf!("no hay una red Wi-Fi conectada", "no active Wi-Fi connection", "nenhuma rede Wi-Fi conectada").to_string())?;
    let output = std::process::Command::new("nmcli")
        .args(["--show-secrets", "-t", "--escape", "yes", "-g", "802-11-wireless.ssid,802-11-wireless-security.key-mgmt,802-11-wireless-security.psk", "connection", "show", &profile])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(crate::tf!("NetworkManager no devolvió los datos de acceso", "NetworkManager did not return the Wi-Fi credentials", "NetworkManager não retornou as credenciais Wi-Fi").to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let values: Vec<String> = text.split_terminator('\n').map(|line| nm_fields(line).into_iter().next().unwrap_or_default()).collect();
    if values.len() < 3 || values[0].is_empty() {
        return Err(crate::tf!("NetworkManager no devolvió los datos de acceso", "NetworkManager did not return the Wi-Fi credentials", "NetworkManager não retornou as credenciais Wi-Fi").to_string());
    }
    let password = values[2].clone();
    Ok((values[0].clone(), values[1].clone(), WifiSecret((!password.is_empty()).then_some(password))))
}

fn render_wifi_qr(payload: &str) -> Result<crate::gfx::Img, String> {
    let code = qrcode::QrCode::new(payload.as_bytes())
        .map_err(|_| crate::tf!("el QR supera el tamaño admitido", "Wi-Fi QR data is too large", "os dados do QR Wi-Fi são muito grandes").to_string())?;
    let modules = code.width();
    const SCALE: usize = 5;
    const MARGIN: usize = 4;
    let side = ((modules + MARGIN * 2) * SCALE) as i32;
    let mut px = vec![0xffff_ffff; (side as usize) * (side as usize)];
    for y in 0..modules {
        for x in 0..modules {
            if code[(x, y)] == qrcode::Color::Dark {
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let px_x = (x + MARGIN) * SCALE + dx;
                        let px_y = (y + MARGIN) * SCALE + dy;
                        px[px_y * side as usize + px_x] = 0xff00_0000;
                    }
                }
            }
        }
    }
    Ok(crate::gfx::Img { w: side, h: side, px })
}

fn wifi_qr_image(backend: &str) -> Result<crate::gfx::Img, String> {
    if backend != "networkmanager" {
        return Err(crate::tf!("iwd no permite leer de forma segura la contraseña guardada", "iwd does not expose the saved passphrase safely", "iwd não expõe a senha salva com segurança").to_string());
    }
    let (ssid, key_mgmt, password) = nm_wifi_credentials()?;
    let payload = WifiSecret(Some(wifi_qr_payload(&ssid, &key_mgmt, password.0.as_deref())?));
    let result = render_wifi_qr(payload.0.as_deref().unwrap_or_default());
    drop(payload);
    result
}

pub fn wifi_share(tx: Sender<Msg>, backend: String) {
    std::thread::spawn(move || {
        let _ = tx.send(Msg::WifiQr(wifi_qr_image(&backend)));
    });
}

fn query_nm(rescan: bool) -> NetState {
    let mut state = NetState { loaded: true, backend: "networkmanager".into(), ..Default::default() };
    match nm_output(&["-t", "-f", "WIFI", "general"]) {
        Ok(value) => state.wifi_on = value.eq_ignore_ascii_case("enabled"),
        Err(error) => state.msg = error.chars().take(80).collect(),
    }
    // Keep the switch visible whenever NetworkManager is reachable, including while its radio is off.
    state.wifi_present = true;
    if !state.wifi_on {
        return state;
    }
    if rescan {
        if let Err(error) = nm_output(&["device", "wifi", "rescan"]) {
            state.msg = error.chars().take(80).collect();
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let known: std::collections::HashSet<String> = nm_output(&["-t", "--escape", "yes", "-g", "802-11-wireless.ssid", "connection", "show"])
        .unwrap_or_default()
        .lines()
        .filter(|ssid| !ssid.is_empty())
        .map(str::to_string)
        .collect();
    let devices = nm_output(&["-t", "--escape", "yes", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device", "status"]).unwrap_or_default();
    let mut active_device = String::new();
    for row in devices.lines().map(nm_fields) {
        if row.get(1).is_some_and(|kind| kind == "wifi") && row.get(2).is_some_and(|status| status == "connected") {
            let name = row.get(3).cloned().unwrap_or_default();
            let device = row.first().cloned().unwrap_or_default();
            active_device = device.clone();
            state.active.push((name, "wi-fi".into(), device));
        }
    }
    let mut args = vec!["-t", "--escape", "yes", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"];
    if rescan {
        args.extend(["--rescan", "no"]);
    }
    let list = match nm_output(&args) {
        Ok(list) => list,
        Err(error) => {
            state.msg = error.chars().take(80).collect();
            return state;
        }
    };
    let mut seen = std::collections::HashSet::new();
    for row in list.lines().map(nm_fields) {
        if row.len() < 4 || row[1].is_empty() || !seen.insert(row[1].clone()) {
            continue;
        }
        let active = row[0] == "*";
        let secure = !row[3].is_empty();
        state.nets.push(WifiNet {
            ssid: row[1].clone(),
            signal: row[2].parse::<u8>().unwrap_or(0).min(100),
            secure,
            active,
            known: known.contains(&row[1]),
            sec: row[3].clone(),
            path: String::new(),
            device: active_device.clone(),
            backend: "networkmanager".into(),
        });
    }
    state.nets.sort_by(|a, b| b.active.cmp(&a.active).then(b.known.cmp(&a.known)).then(b.signal.cmp(&a.signal)));
    state.nets.truncate(16);
    state
}

pub fn refresh_wifi(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Net(query_wifi(false)));
    });
}

/// radio Wi-Fi en iwd
pub fn wifi_cmd(on: bool, tx: Sender<Msg>, mut cur: NetState) {
    let backend = cur.backend.clone();
    cur.busy = true;
    cur.msg = String::new();
    cur.ask.clear();
    let _ = tx.send(Msg::Net(cur));
    std::thread::spawn(move || {
        if backend == "networkmanager" {
            let error = nm_output(&["radio", "wifi", if on { "on" } else { "off" }]).err();
            std::thread::sleep(std::time::Duration::from_millis(250));
            let mut state = query_wifi(false);
            if let Some(error) = error {
                state.msg = error.chars().take(80).collect();
            }
            let _ = tx.send(Msg::Net(state));
            return;
        }
        let mut error = None;
        let Some((c, objects)) = iwd_objects() else {
            let _ = tx.send(Msg::Net(NetState { loaded: true, msg: crate::tf!("iwd не доступен через D-Bus", "iwd is not available on D-Bus", "iwd não está disponível no D-Bus"), ..Default::default() }));
            return;
        };
        let mut changed = false;
        for (path, interfaces) in &objects {
            if !interfaces.contains_key(IWD_DEVICE) { continue }
            let Ok(properties) = Proxy::new(&c, IWD, path.as_str(), "org.freedesktop.DBus.Properties") else { continue };
            match properties.call_method("Set", &(IWD_DEVICE, "Powered", Value::from(on))) {
                Ok(_) => changed = true,
                Err(e) => error = Some(e.to_string()),
            }
        }
        if !changed && error.is_none() {
            error = Some(crate::tf!("в iwd не найдено устройство Wi-Fi", "iwd found no Wi-Fi device", "iwd não encontrou um dispositivo Wi-Fi"));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        let mut s = query_wifi(false);
        if let Some(e) = error { s.msg = e.chars().take(60).collect(); }
        let _ = tx.send(Msg::Net(s));
    });
}

/// обёртка для затирания пароля Wi-Fi при выходе из нити
struct WifiSecret(Option<String>);
impl Drop for WifiSecret {
    fn drop(&mut self) {
        if let Some(s) = self.0.as_mut() {
            aspire_px::ui::wipe(s);
        }
    }
}

#[derive(Default)]
struct IwdAuth {
    network: String,
    password: Option<String>,
}

#[derive(Clone, Default)]
struct IwdAgent {
    auth: Arc<Mutex<IwdAuth>>,
}

impl IwdAgent {
    fn prepare(&self, network: &str, password: &str) {
        if let Ok(mut auth) = self.auth.lock() {
            if let Some(old) = auth.password.as_mut() { aspire_px::ui::wipe(old); }
            auth.network = network.to_string();
            auth.password = Some(password.to_string());
        }
    }

    fn clear(&self) {
        if let Ok(mut auth) = self.auth.lock() {
            if let Some(password) = auth.password.as_mut() { aspire_px::ui::wipe(password); }
            auth.password = None;
            auth.network.clear();
        }
    }
}

#[zbus::interface(name = "net.connman.iwd.Agent")]
impl IwdAgent {
    fn release(&self) {
        self.clear();
    }

    fn request_passphrase(&self, network: OwnedObjectPath) -> zbus::fdo::Result<String> {
        let mut auth = self.auth.lock().map_err(|_| zbus::fdo::Error::Failed("agent busy".into()))?;
        if auth.network != network.as_str() {
            return Err(zbus::fdo::Error::Failed("network does not match".into()));
        }
        auth.password.take().ok_or_else(|| zbus::fdo::Error::Failed("passphrase is unavailable".into()))
    }

    fn cancel(&self, _reason: String) {
        self.clear();
    }
}

static IWD_AUTH: OnceLock<IwdAgent> = OnceLock::new();
static IWD_AUTH_LOCK: Mutex<()> = Mutex::new(());

fn iwd_agent(c: &Connection) -> Result<IwdAgent, String> {
    static ATTACHED: OnceLock<bool> = OnceLock::new();
    let agent = IWD_AUTH.get_or_init(IwdAgent::default).clone();
    if !*ATTACHED.get_or_init(|| c.object_server().at(IWD_AGENT, agent.clone()).is_ok()) {
        return Err("no se pudo registrar el agente iwd".into());
    }
    Ok(agent)
}

fn iwd_error(e: &zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(name, desc, _) => desc.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| name.rsplit('.').next().unwrap_or("iwd falló").to_string()),
        other => other.to_string(),
    }
}

fn needs_passphrase(e: &str) -> bool {
    ["NoAgent", "NotConfigured", "InvalidPassphrase", "AuthenticationFailed", "not configured", "passphrase", "password"].iter().any(|needle| e.contains(needle))
}

fn iwd_connect(n: &WifiNet, password: Option<&str>) -> Result<(), String> {
    let c = system().ok_or_else(|| "no hay conexión a D-Bus".to_string())?;
    let station = Proxy::new(&c, IWD, n.device.as_str(), IWD_STATION).map_err(|e| e.to_string())?;
    if n.active {
        return station.call_method("Disconnect", &()).map(|_| ()).map_err(|e| iwd_error(&e));
    }
    if n.sec == "802.1X" {
        return Err(crate::tf!("red 802.1X: configúrala con iwctl o impala", "802.1X network: configure it with iwctl or impala", "rede 802.1X: configure-a com iwctl ou impala"));
    }
    if n.sec == "wep" {
        return Err(crate::tf!("iwd не поддерживает WEP", "iwd does not support WEP", "iwd não oferece suporte a WEP"));
    }
    let network = Proxy::new(&c, IWD, n.path.as_str(), IWD_NETWORK).map_err(|e| e.to_string())?;
    let auth = if let Some(password) = password {
        let agent = iwd_agent(&c)?;
        agent.prepare(&n.path, password);
        let manager = Proxy::new(&c, IWD, IWD_ROOT, "net.connman.iwd.AgentManager").map_err(|e| e.to_string())?;
        let path = OwnedObjectPath::try_from(IWD_AGENT).map_err(|e| e.to_string())?;
        if let Err(e) = manager.call_method("RegisterAgent", &(path.clone(),)) {
            agent.clear();
            return Err(iwd_error(&e));
        }
        Some((agent, manager, path))
    } else {
        None
    };
    let result = network.call_method("Connect", &()).map(|_| ()).map_err(|e| iwd_error(&e));
    if let Some((agent, manager, path)) = auth {
        let _ = manager.call_method("UnregisterAgent", &(path,));
        agent.clear();
    }
    result
}

/// Conecta o desconecta una red iwd; el secreto solo se entrega al agente D-Bus de esta operación.
pub fn wifi_connect(n: WifiNet, pass: Option<String>, tx: Sender<Msg>, mut cur: NetState) {
    cur.busy = true;
    cur.msg = "подключаюсь…".into();
    cur.ask.clear();
    let _ = tx.send(Msg::Net(cur));
    std::thread::spawn(move || {
        if n.backend == "networkmanager" {
            let pass = WifiSecret(pass);
            let result = if n.active {
                if n.device.is_empty() { Err("NetworkManager did not report the active Wi-Fi device".to_string()) }
                else { nm_output(&["device", "disconnect", &n.device]).map(|_| ()) }
            } else {
                let mut cmd = std::process::Command::new("nmcli");
                cmd.args(["--wait", "15", "device", "wifi", "connect", &n.ssid]);
                if let Some(secret) = pass.0.as_deref().filter(|secret| !secret.is_empty()) {
                    cmd.args(["password", secret]);
                }
                if !n.device.is_empty() {
                    cmd.args(["ifname", &n.device]);
                }
                cmd.output().map_err(|error| error.to_string()).and_then(|output| {
                    if output.status.success() { Ok(()) }
                    else {
                        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
                        Err(if error.is_empty() { format!("nmcli exited with {}", output.status) } else { error })
                    }
                })
            };
            std::thread::sleep(std::time::Duration::from_millis(300));
            let mut state = query_wifi(false);
            if let Err(error) = result {
                state.msg = error.chars().take(80).collect();
                if n.secure && !n.known && pass.0.is_none() {
                    state.ask = n.ssid.clone();
                }
            }
            let _ = tx.send(Msg::Net(state));
            return;
        }
        let _guard = IWD_AUTH_LOCK.lock().ok();
        let pass = WifiSecret(pass);
        let done = |msg: String, ask: bool| {
            let mut s = query_wifi(false);
            s.msg = msg;
            if ask {
                s.ask = n.ssid.clone();
            }
            let _ = tx.send(Msg::Net(s));
        };
        if let Some(p) = pass.0.as_ref().filter(|p| !p.is_empty()) {
            if n.secure && !valid_wpa_passphrase(p) {
                return done(crate::tf!("пароль — 8–63 ASCII-символа", "password must be 8–63 ASCII characters", "a senha precisa ter de 8 a 63 caracteres ASCII"), true);
            }
        }
        match iwd_connect(&n, pass.0.as_deref().filter(|p| !p.is_empty())) {
            Ok(()) => done(String::new(), false),
            Err(e) => {
                let ask = n.secure && needs_passphrase(&e);
                done(e.chars().take(60).collect(), ask)
            }
        }
    });
}

fn scan_wifi_qr() -> Option<String> {
    use std::io::Read;
    use std::process::Stdio;

    let mut child = std::process::Command::new("aspire-shot")
        .args(["area", "--qr-stdout"])
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut output = Vec::new();
    let mut stdout = child.stdout.take()?;
    if (&mut stdout).take(4097).read_to_end(&mut output).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    drop(stdout);
    if output.len() > 4096 {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let success = child.wait().ok()?.success();
    success.then(|| String::from_utf8(output).ok()).flatten().map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// Inicia aspire-shot para leer un QR de Wi-Fi y conecta sin exponer la contraseña en el aviso.
pub fn wifi_qr(tx: Sender<Msg>, mut cur: NetState) {
    if cur.busy {
        return;
    }
    cur.busy = true;
    cur.ask.clear();
    cur.msg = crate::tf!("выбери QR Wi-Fi на снимке", "select a Wi-Fi QR in the screenshot", "selecione um QR de Wi-Fi na captura").into();
    let _ = tx.send(Msg::Net(cur.clone()));
    std::thread::spawn(move || {
        let mut state = cur;
        let Some(text) = scan_wifi_qr() else {
            state.busy = false;
            state.msg = crate::tf!("QR Wi-Fi не распознан", "no Wi-Fi QR was detected", "nenhum QR de Wi-Fi foi detectado").into();
            let _ = tx.send(Msg::Net(state));
            return;
        };
        let Some((ssid, password)) = parse_wifi_qr(&text) else {
            state.busy = false;
            state.msg = crate::tf!("неподдерживаемая сеть в QR", "unsupported Wi-Fi QR", "rede Wi-Fi não compatível no QR").into();
            let _ = tx.send(Msg::Net(state));
            return;
        };
        state = query_wifi(true);
        let network = state.nets.iter().find(|network| network.ssid == ssid).cloned().or_else(|| {
            (state.backend == "networkmanager").then(|| WifiNet {
                ssid: ssid.clone(),
                secure: password.is_some(),
                sec: if password.is_some() { "psk" } else { "open" }.into(),
                backend: state.backend.clone(),
                ..Default::default()
            })
        });
        let Some(network) = network else {
            state.msg = crate::tf!("сеть из QR не видна через iwd", "the QR network is not visible to iwd", "a rede do QR não está visível no iwd").into();
            let _ = tx.send(Msg::Net(state));
            return;
        };
        if network.active {
            state.msg = crate::tf!("сеть уже подключена", "already connected to this network", "esta rede já está conectada").into();
            let _ = tx.send(Msg::Net(state));
            return;
        }
        wifi_connect(network, password, tx, state);
    });
}

// ── bluetooth ───────────────────────────────────────────────────────────────
#[derive(Clone, Default, Debug)]
pub struct BtDev {
    pub path: String,
    pub name: String,
    pub icon: String,
    pub connected: bool,
    pub paired: bool,
    /// доверенное: BlueZ пускает его без вопросов, шелл переподключает (btReconnect)
    pub trusted: bool,
    pub battery: Option<u8>,
}

impl BtDev {
    /// значок по классу устройства из BlueZ (Icon: audio-headset, input-mouse, phone…)
    pub fn icon7(&self) -> &'static str {
        match self.icon.as_str() {
            i if i.contains("audio") || i.contains("headset") || i.contains("headphone") => "music",
            i if i.contains("input") || i.contains("keyboard") || i.contains("mouse") || i.contains("gaming") => "grid",
            i if i.contains("phone") => "bell",
            _ => "bt",
        }
    }

    /// его стоит переподключать само: наушники, колонки, клавиатуры, мыши, а не телефоны и компьютеры,
    /// которые подключаются сами, когда им нужно
    pub fn reconnectable(&self) -> bool {
        self.paired && self.trusted && !self.connected && !self.icon.contains("phone") && !self.icon.contains("computer")
    }
}

#[derive(Clone, Default, Debug)]
pub struct BtState {
    pub present: bool,
    pub powered: bool,
    pub discovering: bool,
    pub adapter: String,
    pub devices: Vec<BtDev>,
    /// что не вышло в последний раз (сопряжение, подключение)
    pub msg: String,
    /// устройство, с которым сейчас идёт сопряжение или подключение
    pub busy: String,
    /// состояние пришло от действия пользователя (а не от сигнала BlueZ): msg и busy — его
    pub op: bool,
}

static SYS: OnceLock<Connection> = OnceLock::new();

/// одно подключение к системной шине на весь шелл (bluez, polkit, профили питания)
pub fn system() -> Option<Connection> {
    static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = INIT.lock().ok()?;
    if let Some(c) = SYS.get() {
        return Some(c.clone());
    }
    let c = Connection::system().ok()?;
    let _ = SYS.set(c.clone());
    Some(c)
}

type Objects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

fn query_bt() -> BtState {
    let mut s = BtState::default();
    let Some(c) = system() else { return s };
    let Ok(p) = Proxy::new(&c, "org.bluez", "/", "org.freedesktop.DBus.ObjectManager") else { return s };
    let Ok(m) = p.call_method("GetManagedObjects", &()) else { return s };
    let Ok(objs) = m.body().deserialize::<Objects>() else { return s };
    let b = |m: &HashMap<String, OwnedValue>, k: &str| matches!(m.get(k).map(|v| &**v), Some(Value::Bool(true)));
    let st = |m: &HashMap<String, OwnedValue>, k: &str| match m.get(k).map(|v| &**v) {
        Some(Value::Str(x)) => x.to_string(),
        _ => String::new(),
    };
    for (path, ifs) in &objs {
        if let Some(a) = ifs.get("org.bluez.Adapter1") {
            if s.adapter.is_empty() {
                s.present = true;
                s.adapter = path.to_string();
                s.powered = b(a, "Powered");
                s.discovering = b(a, "Discovering");
            }
        }
        if let Some(d) = ifs.get("org.bluez.Device1") {
            let name = { let n = st(d, "Alias"); if n.is_empty() { st(d, "Name") } else { n } };
            if name.is_empty() {
                continue;
            }
            let battery = ifs.get("org.bluez.Battery1").and_then(|bt| match bt.get("Percentage").map(|v| &**v) {
                Some(Value::U8(x)) => Some(*x),
                _ => None,
            });
            s.devices.push(BtDev { path: path.to_string(), name, icon: st(d, "Icon"), connected: b(d, "Connected"), paired: b(d, "Paired"), trusted: b(d, "Trusted"), battery });
        }
    }
    s.devices.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.paired.cmp(&a.paired)).then(a.name.cmp(&b.name)));
    s
}

pub fn refresh_bt(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Bt(query_bt()));
    });
}

pub fn spawn_bt(tx: Sender<Msg>) {
    std::thread::Builder::new()
        .name("bluez".into())
        .spawn(move || {
            let Some(c) = system() else { return };
            let _ = tx.send(Msg::Bt(query_bt()));
            let Ok(rule) = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.bluez").map(|r| r.build()) else { return };
            let Ok(it) = MessageIterator::for_match_rule(rule, &c, Some(64)) else { return };
            // пачки сигналов при поиске устройств сворачиваем в один опрос (trailing-edge не теряется)
            let (btx, brx) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || {
                for m in it {
                    if m.is_ok() && btx.send(()).is_err() {
                        return;
                    }
                }
            });
            while brx.recv().is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(300));
                while brx.try_recv().is_ok() {}
                if tx.send(Msg::Bt(query_bt())).is_err() {
                    return;
                }
            }
        })
        .ok();
}

pub fn bt_power(adapter: &str, on: bool, tx: Sender<Msg>) {
    let a = adapter.to_string();
    std::thread::spawn(move || {
        if let Some(c) = system() {
            if let Ok(p) = Proxy::new(&c, "org.bluez", a, "org.freedesktop.DBus.Properties") {
                let _ = p.call_method("Set", &("org.bluez.Adapter1", "Powered", Value::from(on)));
            }
        }
        let _ = tx.send(Msg::Bt(BtState { op: true, ..query_bt() }));
    });
}

/// короткая причина ошибки BlueZ: org.bluez.Error.AuthenticationFailed → «AuthenticationFailed»
fn bt_err(e: &zbus::Error) -> String {
    let t = match e {
        zbus::Error::MethodError(name, desc, _) => desc.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| name.rsplit('.').next().unwrap_or("").to_string()),
        x => x.to_string(),
    };
    t.chars().take(60).collect()
}

/// подключить или отключить. Новое устройство сначала сопрягается (Pair) и становится доверенным
/// (Trusted: потом подключается само, без вопросов), иначе Connect у новых наушников не выходит
pub fn bt_toggle_dev(d: BtDev, tx: Sender<Msg>, mut cur: BtState) {
    cur.busy = d.path.clone();
    cur.msg.clear();
    cur.op = true;
    let _ = tx.send(Msg::Bt(cur));
    std::thread::spawn(move || {
        let mut msg = String::new();
        if let Some(c) = system() {
            let run = || -> Result<(), zbus::Error> {
                let dev = Proxy::new(&c, "org.bluez", d.path.as_str(), "org.bluez.Device1")?;
                if d.connected {
                    return dev.call_method("Disconnect", &()).map(|_| ());
                }
                if !d.paired {
                    dev.call_method("Pair", &())?;
                    let props = Proxy::new(&c, "org.bluez", d.path.as_str(), "org.freedesktop.DBus.Properties")?;
                    let _ = props.call_method("Set", &("org.bluez.Device1", "Trusted", Value::from(true)));
                }
                dev.call_method("Connect", &()).map(|_| ())
            };
            if let Err(e) = run() {
                msg = bt_err(&e);
            }
        }
        let mut s = query_bt();
        s.msg = msg;
        s.op = true;
        s.busy = String::new();
        let _ = tx.send(Msg::Bt(s));
    });
}

pub fn bt_scan(adapter: &str, tx: Sender<Msg>) {
    let a = adapter.to_string();
    std::thread::spawn(move || {
        let Some(c) = system() else { return };
        let Ok(p) = Proxy::new(&c, "org.bluez", a, "org.bluez.Adapter1") else { return };
        let _ = p.call_method("StartDiscovery", &());
        let _ = tx.send(Msg::Bt(BtState { op: true, ..query_bt() }));
        std::thread::sleep(std::time::Duration::from_secs(12));
        let _ = p.call_method("StopDiscovery", &());
        let _ = tx.send(Msg::Bt(query_bt()));
    });
}

/// забыть сопряжённое устройство (Adapter1.RemoveDevice): потом его можно сопрячь заново
pub fn bt_forget(adapter: &str, path: &str, tx: Sender<Msg>, mut cur: BtState) {
    cur.busy = path.to_string();
    cur.msg.clear();
    cur.op = true;
    let _ = tx.send(Msg::Bt(cur));
    let (a, d) = (adapter.to_string(), path.to_string());
    std::thread::spawn(move || {
        let mut msg = String::new();
        if let Some(c) = system() {
            let run = || -> Result<(), zbus::Error> {
                let p = Proxy::new(&c, "org.bluez", a.as_str(), "org.bluez.Adapter1")?;
                let dev = zbus::zvariant::ObjectPath::try_from(d.as_str()).map_err(zbus::Error::from)?;
                p.call_method("RemoveDevice", &(dev,)).map(|_| ())
            };
            if let Err(e) = run() {
                msg = bt_err(&e);
            }
        }
        let mut s = query_bt();
        s.msg = msg;
        s.op = true;
        s.busy = String::new();
        let _ = tx.send(Msg::Bt(s));
    });
}

/// переподключить сопряжённые доверенные устройства (наушники, клавиатуры…) по одному: когда
/// bluetooth включился. Выключенное устройство просто не ответит — это не ошибка, её не показываем
pub fn bt_reconnect(paths: Vec<String>, tx: Sender<Msg>) {
    if paths.is_empty() {
        return;
    }
    std::thread::Builder::new()
        .name("bt-reconnect".into())
        .spawn(move || {
            let Some(c) = system() else { return };
            for p in &paths {
                if let Ok(dev) = Proxy::new(&c, "org.bluez", p.as_str(), "org.bluez.Device1") {
                    let _ = dev.call_method("Connect", &());
                }
            }
            let _ = tx.send(Msg::Bt(query_bt()));
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_qr_decodes_escaped_ssids_and_passwords() {
        assert_eq!(
            parse_wifi_qr(r"WIFI:T:WPA;S:Cafe\:Guest;P:p\;assword;;"),
            Some(("Cafe:Guest".into(), Some("p;assword".into())))
        );
        assert_eq!(parse_wifi_qr("WIFI:T:nopass;S:Guest;;"), Some(("Guest".into(), None)));
    }

    #[test]
    fn wifi_qr_rejects_invalid_passwords_unsupported_security_and_controls() {
        assert!(parse_wifi_qr("WIFI:T:WPA;S:Home;P:short;;").is_none());
        assert!(parse_wifi_qr("WIFI:T:WPA2-EAP;S:Office;P:longpassword;;").is_none());
        assert!(parse_wifi_qr("WIFI:T:WPA;S:Home;P:password\n123;;").is_none());
        assert!(parse_wifi_qr("WIFI:T:WPA;S:Home;P:password\\").is_none());
        assert!(parse_wifi_qr("WIFI:T:nopass;S:Guest;P:secret;;").is_none());
    }

    #[test]
    fn generated_wifi_qr_includes_password_and_escapes_delimiters() {
        let payload = wifi_qr_payload("Cafe;Guest", "wpa-psk", Some("p;assword:42")).unwrap();
        assert_eq!(payload, r"WIFI:T:WPA;S:Cafe\;Guest;P:p\;assword\:42;;");
        assert_eq!(parse_wifi_qr(&payload), Some(("Cafe;Guest".into(), Some("p;assword:42".into()))));

        let open = wifi_qr_payload("Guest", "", None).unwrap();
        assert_eq!(open, "WIFI:T:nopass;S:Guest;;");
        assert_eq!(parse_wifi_qr(&open), Some(("Guest".into(), None)));
        assert!(wifi_qr_payload("Office", "wpa-eap", Some("password" )).is_err());
    }

    #[test]
    fn generated_wifi_qr_bitmap_has_a_quiet_zone_and_dark_modules() {
        let image = render_wifi_qr("WIFI:T:nopass;S:Guest;;").unwrap();
        assert!(image.w >= 100);
        assert_eq!(image.w, image.h);
        assert_eq!(image.px[0], 0xffff_ffff);
        assert!(image.px.iter().any(|pixel| *pixel == 0xff00_0000));
    }

    #[test]
    fn iwd_signal_strength_is_mapped_to_bar_percentage() {
        assert_eq!(signal_percent(0), 100);
        assert_eq!(signal_percent(-4_000), 60);
        assert_eq!(signal_percent(-5_000), 50);
        assert_eq!(signal_percent(-10_000), 0);
        assert_eq!(signal_percent(i16::MIN), 0);
    }

    #[test]
    fn iwd_security_types_are_labeled_for_the_wifi_view() {
        assert_eq!(security_label("open"), "");
        assert_eq!(security_label("psk"), "WPA");
        assert_eq!(security_label("8021x"), "802.1X");
        assert!(needs_passphrase("net.connman.iwd.NotConfigured"));
    }

    #[test]
    fn nmcli_fields_keep_escaped_delimiters_and_control_characters() {
        assert_eq!(nm_fields(r"*:Cafe\:Home:81:WPA2\\WPA3"), vec!["*", "Cafe:Home", "81", r"WPA2\WPA3"].into_iter().map(str::to_string).collect::<Vec<_>>());
        assert_eq!(nm_fields(r"*:line\nbreak:20:"), vec!["*", "line\nbreak", "20", ""].into_iter().map(str::to_string).collect::<Vec<_>>());
    }

    #[test]
    fn iwd_device_keeps_power_control_available_without_station_interface() {
        assert_eq!(select_wifi_backend("iwd", true, false, false), "iwd");
        assert_eq!(select_wifi_backend("auto", true, false, true), "iwd");
    }
}
