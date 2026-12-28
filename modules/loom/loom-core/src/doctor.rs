//! Comprobaciones del entorno para `loom doctor`.
//!
//! No modifica nada: solo lee configuración y estado. Cada comprobación
//! devuelve `ok`, `warn` o `fail` con un detalle legible.

use crate::lookup;
use crate::store::Store;
use crate::tinty::Tinty;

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
    /// 2 si falla una comprobación, 0 si todo está correcto o solo hay avisos.
    pub fn exit_code(&self) -> u8 {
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

pub fn run(store: &Store, tinty: &Tinty) -> Report {
    let checks = vec![
        check_tinty(tinty),
        check_current(store, tinty),
        check_engine(),
        check_config(store),
        check_history(store),
        check_shell(),
        check_wallpaper(),
    ];

    Report { checks }
}

fn check_tinty(tinty: &Tinty) -> Check {
    if !tinty.is_available() {
        return Check {
            name: "tinty",
            status: CheckStatus::Warn,
            detail: "no se encontró en PATH; los temas locales siguen disponibles".to_string(),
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
    let current = dirs::data_dir().map(|d| d.join("loom/current.yaml"));
    match current {
        Some(p) if p.is_file() => Check { name: "paleta", status: CheckStatus::Ok, detail: format!("tema actual: {}", p.display()) },
        Some(_) => Check { name: "paleta", status: CheckStatus::Warn, detail: "sin tema aplicado aún (loom apply)".to_string() },
        None => Check { name: "paleta", status: CheckStatus::Warn, detail: "no se pudo resolver data dir".to_string() },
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

fn check_shell() -> Check {
    if crate::process::command_exists("aspire-shell") {
        Check {
            name: "aspire-shell",
            status: CheckStatus::Ok,
            detail: "disponible para aplicar temas y fondos".to_string(),
        }
    } else {
        Check {
            name: "aspire-shell",
            status: CheckStatus::Warn,
            detail: "no está en PATH; LOOM puede editar y guardar temas locales".to_string(),
        }
    }
}

fn check_wallpaper() -> Check {
    Check {
        name: "fondo",
        status: CheckStatus::Ok,
        detail: "Aspire Shell aplica los fondos".to_string(),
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
                name: "aspire-shell",
                status: CheckStatus::Fail,
                detail: String::new(),
            }],
        };
        assert_eq!(fail.exit_code(), 2);

        let missing_tinty = Report {
            checks: vec![Check {
                name: "tinty",
                status: CheckStatus::Warn,
                detail: String::new(),
            }],
        };
        assert_eq!(missing_tinty.exit_code(), 0);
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
