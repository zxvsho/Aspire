//! `loom config get|set`: preferencias de Loom con claves desconocidas intactas.

use crate::cli::ConfigCommand;
use crate::output::Out;
use loom_core::error::{LoomError, Result};
use loom_core::store::{Config, Store};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
enum ConfigKey {
    WallhavenApiKey,
    WallpaperFolder,
    Targets,
    Live,
}

impl ConfigKey {
    fn parse(key: &str) -> Result<Self> {
        match key {
            "wallhaven_api_key" => Ok(Self::WallhavenApiKey),
            "wallpaper_folder" => Ok(Self::WallpaperFolder),
            "targets" => Ok(Self::Targets),
            "live" => Ok(Self::Live),
            other => Err(LoomError::Usage(format!(
                "clave desconocida `{other}`; usa wallhaven_api_key, wallpaper_folder, targets o live"
            ))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::WallhavenApiKey => "wallhaven_api_key",
            Self::WallpaperFolder => "wallpaper_folder",
            Self::Targets => "targets",
            Self::Live => "live",
        }
    }

    fn value(self, config: &Config) -> Value {
        match self {
            Self::WallhavenApiKey => json!(config.wallhaven_api_key),
            Self::WallpaperFolder => json!(config
                .wallpaper_folder
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())),
            Self::Targets => json!(config.targets),
            Self::Live => json!(config.live),
        }
    }
}

pub(crate) fn config_command(out: &Out, store: &Store, action: ConfigCommand) -> Result<()> {
    match action {
        ConfigCommand::Get { key } => {
            let key = ConfigKey::parse(&key)?;
            let loaded = store.load_config();
            if let Some(warning) = &loaded.warning {
                out.warn(warning);
            }
            let value = key.value(&loaded.config);
            if out.json {
                return out.json(&json!({ "key": key.name(), "value": value }));
            }
            out.data(human_config_value(&value));
            Ok(())
        }
        ConfigCommand::Set { key, value } => {
            let key = ConfigKey::parse(&key)?;
            let value = value
                .ok_or_else(|| LoomError::Usage(format!("falta el valor para `{}`", key.name())))?;
            let config = store.update_config(|config| apply_config_value(config, key, &value))?;

            let value = key.value(&config);
            if out.json {
                return out.json(&json!({ "key": key.name(), "value": value }));
            }
            out.info(format!("{} = {}", key.name(), human_config_value(&value)));
            Ok(())
        }
    }
}

fn apply_config_value(config: &mut Config, key: ConfigKey, value: &str) -> Result<()> {
    match key {
        ConfigKey::WallhavenApiKey => {
            let value = value.trim();
            config.wallhaven_api_key = if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            };
        }
        ConfigKey::WallpaperFolder => {
            let value = value.trim();
            config.wallpaper_folder = if value.is_empty() {
                None
            } else {
                Some(expand_tilde(value))
            };
        }
        ConfigKey::Targets => {
            config.targets = value
                .split(',')
                .map(str::trim)
                .filter(|target| !target.is_empty())
                .map(str::to_owned)
                .collect();
        }
        ConfigKey::Live => {
            config.live = parse_bool(value)?;
        }
    }
    Ok(())
}

fn expand_tilde(value: &str) -> PathBuf {
    if value == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(value));
    }
    if let Some(rest) = value.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(value)
}

fn parse_bool(value: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "si" | "sí" | "on" | "yes" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(LoomError::Usage(format!(
            "valor booleano no válido `{value}`; usa true o false"
        ))),
    }
}

fn human_config_value(value: &Value) -> String {
    match value {
        Value::Null => "(sin definir)".to_string(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => {
            if *flag {
                "sí".to_string()
            } else {
                "no".to_string()
            }
        }
        Value::Array(items) if items.is_empty() => "(ninguno)".to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}
