//! Comprobaciones del entorno para `loom doctor`.
//!
//! No modifica nada: solo lee configuración y estado. Cada comprobación
//! devuelve `ok`, `warn` o `fail` con un detalle legible.

use crate::apply;
use crate::lookup;
use crate::store::Store;
use crate::tinty::Tinty;
use std::path::Path;

/// Resultado de una comprobación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    /// 3 si falta una dependencia obligatoria (tinty), 2 si algo más falla,
    /// 0 si todo está correcto o solo hay avisos.
    pub fn exit_code(&self) -> u8 {
        let tinty_failed = self
            .checks
            .iter()
            .any(|check| check.name == "tinty" && check.status == CheckStatus::Fail);
        if tinty_failed {
            return 3;
        }
        if self
            .checks
            .iter()
            .any(|check| check.status == CheckStatus::Fail)
        {
            return 2;
        }
        0
    }
}

const MANGO_KEYS: [&str; 4] = ["border_color", "focus_color", "urgent_color", "border_px"];

pub fn run(store: &Store, tinty: &Tinty) -> Report {
    let checks = vec![
        check_tinty(tinty),
        check_current(store, tinty),
        check_engine(),
        check_config(store),
        check_history(store),
        check_overrides(),
        check_mango(),
        check_aspire_bg(),
        check_targets(),
        check_wallpaper(),
    ];

    Report { checks }
}

fn check_tinty(tinty: &Tinty) -> Check {
    if !tinty.is_available() {
        return Check {
            name: "tinty",
            status: CheckStatus::Fail,
            detail: "no se encontró en PATH".to_string(),
        };
    }
    match tinty.version() {
        Ok(version) => Check {
            name: "tinty",
            status: CheckStatus::Ok,
            detail: version,
        },
        Err(error) => Check {
            name: "tinty",
            status: CheckStatus::Warn,
            detail: format!("presente pero no responde: {error}"),
        },
    }
}

fn check_current(store: &Store, tinty: &Tinty) -> Check {
    match lookup::current(tinty, store) {
        Ok(Some(current)) => Check {
            name: "tema-actual",
            status: CheckStatus::Ok,
            detail: format!("{} ({})", current.name, current.theme.source()),
        },
        Ok(None) => Check {
            name: "tema-actual",
            status: CheckStatus::Warn,
            detail: "no hay tema aplicado".to_string(),
        },
        Err(error) => Check {
            name: "tema-actual",
            status: CheckStatus::Warn,
            detail: error.to_string(),
        },
    }
}

fn check_engine() -> Check {
    let current = dirs::data_dir().map(|d| d.join("loom/current.json"));
    match current {
        Some(p) if p.is_file() => Check { name: "motor", status: CheckStatus::Ok, detail: format!("tema actual: {}", p.display()) },
        Some(_) => Check { name: "motor", status: CheckStatus::Warn, detail: "sin tema aplicado aún (loom apply)".to_string() },
        None => Check { name: "motor", status: CheckStatus::Warn, detail: "no se pudo resolver data dir".to_string() },
    }
}

fn check_config(store: &Store) -> Check {
    let loaded = store.load_config();
    match loaded.warning {
        Some(warning) => Check {
            name: "config",
            status: CheckStatus::Warn,
            detail: warning,
        },
        None => Check {
            name: "config",
            status: CheckStatus::Ok,
            detail: format!("{}", store.config_path().display()),
        },
    }
}

fn check_history(store: &Store) -> Check {
    let path = store.history_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Check {
                name: "historial",
                status: CheckStatus::Ok,
                detail: "sin historial todavía".to_string(),
            };
        }
        Err(error) => {
            return Check {
                name: "historial",
                status: CheckStatus::Warn,
                detail: format!("no se pudo leer {}: {error}", path.display()),
            };
        }
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(_) => Check {
            name: "historial",
            status: CheckStatus::Ok,
            detail: format!("{} entradas", store.history().len()),
        },
        Err(error) => Check {
            name: "historial",
            status: CheckStatus::Warn,
            detail: format!("historial inválido, no se borrará: {error}"),
        },
    }
}

fn check_overrides() -> Check {
    match apply::color_overrides() {
        Ok(overrides) => Check {
            name: "overrides",
            status: CheckStatus::Ok,
            detail: format!(
                "{} semánticos, {} ANSI",
                overrides.semantic.len(),
                overrides.ansi.len()
            ),
        },
        Err(error) => Check {
            name: "overrides",
            status: CheckStatus::Warn,
            detail: error.to_string(),
        },
    }
}

fn check_mango() -> Check {
    let Some(home) = dirs::home_dir() else {
        return Check {
            name: "mango",
            status: CheckStatus::Warn,
            detail: "no se pudo determinar HOME".to_string(),
        };
    };
    let path = home.join(".config/mango/config.toml");
    if !path.is_file() {
        return Check {
            name: "mango",
            status: CheckStatus::Warn,
            detail: format!("no existe {}", path.display()),
        };
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            return Check {
                name: "mango",
                status: CheckStatus::Warn,
                detail: format!("no se pudo leer {}: {error}", path.display()),
            };
        }
    };
    let document: toml::Value = match toml::from_str(&text) {
        Ok(document) => document,
        Err(error) => {
            return Check {
                name: "mango",
                status: CheckStatus::Fail,
                detail: format!("config.toml inválido: {error}"),
            };
        }
    };
    let missing = MANGO_KEYS
        .iter()
        .filter(|key| {
            document.get(**key).is_none()
                && document
                    .get("global")
                    .and_then(|global| global.get(**key))
                    .is_none()
        })
        .copied()
        .collect::<Vec<_>>();
    if missing.is_empty() {
        Check {
            name: "mango",
            status: CheckStatus::Ok,
            detail: "claves de borde presentes".to_string(),
        }
    } else {
        Check {
            name: "mango",
            status: CheckStatus::Warn,
            detail: format!("faltan claves: {}", missing.join(", ")),
        }
    }
}

fn check_aspire_bg() -> Check {
    // Aspire Shell gestiona el fondo (motor activo del compositor/shell).
    let shell_cfg = dirs::home_dir().map(|home| home.join(".config/aspire-shell/shell.json"));
    match shell_cfg.as_deref() {
        Some(path) if path.is_file() => Check {
            name: "fondos",
            status: CheckStatus::Ok,
            detail: format!("motor Aspire Shell: {}", path.display()),
        },
        _ => {
            let has_swaybg = crate::process::command_exists("swaybg");
            Check {
                name: "fondos",
                status: if has_swaybg { CheckStatus::Ok } else { CheckStatus::Warn },
                detail: if has_swaybg {
                    "swaybg disponible (sin Aspire Shell)".to_string()
                } else {
                    "ni Aspire Shell ni swaybg detectados".to_string()
                },
            }
        }
    }
}

fn check_targets() -> Check {
    check_file(
        "targets",
        dirs::home_dir()
            .map(|home| home.join(".config/theme-engine/targets.toml"))
            .as_deref(),
        "recargas por aplicación",
    )
}

fn check_file(name: &'static str, path: Option<&Path>, description: &str) -> Check {
    match path {
        Some(path) if path.is_file() => Check {
            name,
            status: CheckStatus::Ok,
            detail: format!("{description}: {}", path.display()),
        },
        Some(path) => Check {
            name,
            status: CheckStatus::Warn,
            detail: format!("no existe {}", path.display()),
        },
        None => Check {
            name,
            status: CheckStatus::Warn,
            detail: "no se pudo determinar HOME".to_string(),
        },
    }
}

fn check_wallpaper() -> Check {
    Check {
        name: "fondo",
        status: CheckStatus::Ok,
        detail: "backend configurable: wallpaper_cmd / swww / awww / swaybg / aspire-shell".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Paths;

    #[test]
    fn report_exit_codes_follow_severity() {
        let ok = Report {
            checks: vec![Check {
                name: "config",
                status: CheckStatus::Ok,
                detail: String::new(),
            }],
        };
        assert_eq!(ok.exit_code(), 0);

        let warn = Report {
            checks: vec![Check {
                name: "config",
                status: CheckStatus::Warn,
                detail: String::new(),
            }],
        };
        assert_eq!(warn.exit_code(), 0);

        let fail = Report {
            checks: vec![Check {
                name: "mango",
                status: CheckStatus::Fail,
                detail: String::new(),
            }],
        };
        assert_eq!(fail.exit_code(), 2);

        let missing_tinty = Report {
            checks: vec![Check {
                name: "tinty",
                status: CheckStatus::Fail,
                detail: String::new(),
            }],
        };
        assert_eq!(missing_tinty.exit_code(), 3);
    }

    #[test]
    fn config_check_accepts_a_temp_store() {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = Store::with_paths(Paths::at(directory.path()));
        let check = check_config(&store);
        assert_eq!(check.status, CheckStatus::Ok);
        drop(directory);
    }
}
