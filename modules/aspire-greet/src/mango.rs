use serde_json::Value;
use std::process::{Command, Stdio};

fn xkb_value(value: &Value, key: &str, allowed: &str, max: usize) -> Option<String> {
    let value = value.get(key)?.as_str()?.trim();
    (!value.is_empty() && value.len() <= max && value.chars().all(|c| c.is_ascii_alphanumeric() || allowed.contains(c)))
        .then(|| value.to_string())
}

pub fn config(look: &Value) -> String {
    let mut out = String::from("# Aspire Greeter compositor; never loads the user's Mango config.\nanimations = 0\nlayer_animations = 0\n");
    if look.get("greetNumlock").and_then(Value::as_bool).unwrap_or(true) {
        out.push_str("numlock_on = 1\n");
    }
    if let Some(layout) = xkb_value(look, "kbLayout", ",_-()", 120) {
        out.push_str(&format!("xkb_rules_layout = {layout:?}\n"));
    }
    if let Some(variant) = xkb_value(look, "kbVariant", ",_-", 120) {
        out.push_str(&format!("xkb_rules_variant = {variant:?}\n"));
    }
    if let Some(options) = xkb_value(look, "kbSwitch", ",_:-()", 200) {
        out.push_str(&format!("xkb_rules_options = {options:?}\n"));
    }
    if std::path::Path::new("/usr/share/icons/aspire-cursor/cursors").is_dir() {
        out.push_str("cursor_theme = \"aspire-cursor\"\ncursor_size = 24\n");
    }
    out.push_str(&monitor_rules(look));
    out
}

fn monitor_rules(look: &Value) -> String {
    let mut out = String::new();
    let Some(monitors) = look.get("monitorLayout").and_then(Value::as_array) else { return out };
    for monitor in monitors {
        let Some(name) = monitor.get("name").and_then(Value::as_str) else { continue };
        if name.is_empty() || name.len() > 96 || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) {
            continue;
        }
        let Some(x) = monitor.get("x").and_then(Value::as_i64).filter(|n| (-65_536..=65_536).contains(n)) else { continue };
        let Some(y) = monitor.get("y").and_then(Value::as_i64).filter(|n| (-65_536..=65_536).contains(n)) else { continue };
        let pattern = format!("^{}$", name.replace('.', r"\."));
        let Ok(pattern) = serde_json::to_string(&pattern) else { continue };
        let enabled = monitor.get("enabled").and_then(Value::as_bool).unwrap_or(true);
        out.push_str(&format!("\n[[rule.monitor_rule]]\nname = {pattern}\ndisable = {}\nx = {x}\ny = {y}\n", u8::from(!enabled)));
        if !enabled {
            continue;
        }
        if let (Some(width), Some(height)) = (
            monitor.get("width").and_then(Value::as_i64).filter(|n| (1..=32_768).contains(n)),
            monitor.get("height").and_then(Value::as_i64).filter(|n| (1..=32_768).contains(n)),
        ) {
            out.push_str(&format!("width = {width}\nheight = {height}\n"));
        }
        if let Some(refresh) = monitor.get("refresh").and_then(Value::as_f64).filter(|n| n.is_finite() && (1.0..=1000.0).contains(n)) {
            out.push_str(&format!("refresh = {refresh:.3}\n"));
        }
        if let Some(scale) = monitor.get("scale").and_then(Value::as_f64).filter(|n| n.is_finite() && (0.1..=8.0).contains(n)) {
            out.push_str(&format!("scale = {scale:.3}\n"));
        }
        if let Some(rr) = monitor.get("rr").and_then(Value::as_u64).filter(|n| *n <= 7) {
            out.push_str(&format!("rr = {rr}\n"));
        }
        if let Some(vrr) = monitor.get("vrr").and_then(Value::as_bool) {
            out.push_str(&format!("vrr = {}\n", u8::from(vrr)));
        }
    }
    out
}

fn dispatch(command: &str) {
    let _ = Command::new("mmsg")
        .args(["dispatch", command])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub fn quit() {
    dispatch("quit");
}

pub fn next_layout() {
    dispatch("switch_keyboard_layout");
}

fn monitor_names() -> Vec<String> {
    let Ok(out) = Command::new("mmsg").args(["get", "all-monitors"]).stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<Value>(&out.stdout) else { return Vec::new() };
    let Some(monitors) = json
        .get("all_monitors")
        .or_else(|| json.get("all-monitors"))
        .or_else(|| json.get("monitors"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    monitors
        .iter()
        .filter_map(|m| m["name"].as_str())
        .filter(|name| !name.is_empty() && name.len() <= 96 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
        .map(str::to_string)
        .collect()
}

fn set_monitors_power(action: &str) {
    for name in monitor_names() {
        dispatch(&format!("{action},{name}"));
    }
}

pub fn monitors_off() {
    set_monitors_power("sleep_monitor");
}

pub fn monitors_on() {
    set_monitors_power("wakeup_monitor");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_uses_safe_mango_keyboard_values() {
        let config = config(&serde_json::json!({
            "greetNumlock": true,
            "kbLayout": "us,latam",
            "kbVariant": ",",
            "kbSwitch": "grp:alt_shift_toggle"
        }));
        assert!(config.contains("xkb_rules_layout = \"us,latam\"\n"));
        assert!(config.contains("xkb_rules_options = \"grp:alt_shift_toggle\"\n"));
        assert!(config.contains("xkb_rules_variant = \",\"\n"));
        assert!(config.contains("numlock_on = 1\n"));
        assert!(!config.contains("source=") && !config.contains("exec_once"));
    }

    #[test]
    fn config_rejects_mango_directives_in_theme_fields() {
        let config = config(&serde_json::json!({
            "kbLayout": "us\nexec_once=malicious",
            "kbSwitch": "grp:alt_shift_toggle\nsource=/tmp/config"
        }));
        assert!(!config.contains("exec_once"));
        assert!(!config.contains("source="));
        assert!(!config.contains("xkb_rules_layout"));
        assert!(!config.contains("xkb_rules_options"));
    }

    #[test]
    fn config_uses_the_saved_monitor_arrangement_and_settings() {
        let config = config(&serde_json::json!({
            "monitorLayout": [
                {"name":"HDMI-A-1", "enabled":true, "x":0, "y":0, "width":1680, "height":1050, "refresh":59.954, "scale":1.0, "rr":0, "vrr":false},
                {"name":"eDP-1", "enabled":true, "x":1680, "y":0, "width":1920, "height":1080, "refresh":60.0, "scale":1.25, "rr":1, "vrr":true},
                {"name":"DP-2", "enabled":false, "x":-1680, "y":0}
            ]
        }));
        assert!(config.contains("name = \"^HDMI-A-1$\"\ndisable = 0\nx = 0\ny = 0\nwidth = 1680\nheight = 1050\nrefresh = 59.954\nscale = 1.000\nrr = 0\nvrr = 0\n"));
        assert!(config.contains("name = \"^eDP-1$\"\ndisable = 0\nx = 1680\ny = 0\nwidth = 1920\nheight = 1080\nrefresh = 60.000\nscale = 1.250\nrr = 1\nvrr = 1\n"));
        assert!(config.contains("name = \"^DP-2$\"\ndisable = 1\nx = -1680\ny = 0\n"));
    }

    #[test]
    fn config_rejects_unsafe_monitor_names_and_positions() {
        let config = config(&serde_json::json!({
            "monitorLayout": [
                {"name":"HDMI-A-1\"\nexec_once=bad", "enabled":true, "x":0, "y":0},
                {"name":"DP-1", "enabled":true, "x":999999, "y":0}
            ]
        }));
        assert!(!config.contains("exec_once=bad"));
        assert!(!config.contains("name = "));
    }
}