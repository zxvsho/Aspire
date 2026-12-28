//! Destinos reales de publicación, consumo y recarga del motor Aspire.

use crate::color_settings::{ApplicationTargets, ColorSettings};
use crate::theme_engine::{self, custom_template_dir};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct Target {
    pub id: String,
    pub label: String,
    pub connection: String,
    pub managed: Option<bool>,
}

fn label(id: &str) -> &str {
    match id {
        "neovim" => "Neovim",
        "zed" => "Zed",
        "vscode" => "VS Code",
        "kitty" => "Kitty",
        "foot" => "Foot",
        "alacritty" => "Alacritty",
        "ghostty" => "Ghostty",
        "mango" => "MangoWM",
        "waybar" => "Waybar",
        "mako" => "Mako",
        "fuzzel" => "Fuzzel",
        "cava" => "Cava",
        "gtk" => "GTK",
        "rofi" => "Rofi",
        other => other,
    }
}

pub fn list() -> Result<Vec<Target>> {
    let settings = ColorSettings::load()?;
    let mut targets = BTreeMap::<String, Target>::new();
    let mut add = |id: &str, connection: &str, managed: Option<bool>| {
        targets.entry(id.to_owned()).or_insert_with(|| Target {
            id: id.into(),
            label: label(id).into(),
            connection: connection.into(),
            managed,
        });
    };
    for (id, enabled) in ApplicationTargets::NAMES
        .into_iter()
        .zip(settings.applications.values())
    {
        if id != "vscode" || enabled {
            add(id, "Publicación de Aspire", Some(enabled));
        }
    }
    // Destinos adicionales detectados en el equipo. Solo aparecen las apps que
    // existen; así el catálogo de LOOM no queda lleno de opciones inutilizables.
    let home = dirs::home_dir().context("no se pudo resolver HOME")?;
    let config = dirs::config_dir();
    let data = dirs::data_dir();
    let detected = [
        ("btop", "btop", &["btop"][..]),
        ("cava", "cava", &["cava"]),
        ("chromium", "chromium", &["chromium"]),
        ("firefox", "firefox", &["mozilla/firefox", "librewolf"]),
        ("floorp", "floorp", &["floorp"]),
        ("gtk", "gtk", &["gtk-3.0", "gtk-4.0"]),
        ("htop", "htop", &["htop"]),
        ("mangohud", "mangohud", &["MangoHud"]),
        ("mpv", "mpv", &["mpv"]),
        ("nemo", "nemo", &["nemo"]),
        ("pcmanfm", "pcmanfm", &["pcmanfm"]),
        ("qt", "qt6ct", &["qt6ct"]),
        ("rofi", "rofi", &["rofi"]),
        ("thunar", "thunar", &["Thunar"]),
        ("vesktop", "vesktop", &["vesktop"]),
        ("equibop", "equibop", &["equibop"]),
        ("waybar", "waybar", &["waybar"]),
        ("yazi", "yazi", &["yazi"]),
        ("zathura", "zathura", &["zathura"]),
    ];
    for (id, binary, folders) in detected {
        let in_path = std::env::var_os("PATH").is_some_and(|path| {
            std::env::split_paths(&path).any(|dir| {
                let path = dir.join(binary);
                path.is_file()
            })
        });
        let has_config = config.as_ref().is_some_and(|root| {
            folders.iter().any(|folder| root.join(folder).exists())
        }) || data.as_ref().is_some_and(|root| {
            folders.iter().any(|folder| root.join(folder).exists())
        }) || folders.iter().any(|folder| {
            let lower = folder.to_ascii_lowercase();
            home.join(format!(".{lower}")).exists()
        });
        if in_path || has_config {
            add(id, "Detectado en el sistema", None);
        }
    }
    add("loom", "Lector de la paleta compartida", None);
    for (id, connection) in [
        ("aspire-bg", "Importa aspire-core"),
        ("aspire-clip", "Importa aspire-core"),
        ("aspire-menu", "Lee la paleta compartida de Aspire"),
        ("aspire-themes", "Importa aspire-core"),
    ] {
        if home.join(".local/bin").join(id).is_file()
            || home
                .join(".dots/aspire")
                .join(id)
                .join("Cargo.toml")
                .is_file()
        {
            add(id, connection, None);
        }
    }
    if let Some(config) = dirs::config_dir() {
        if config.join("rofi").is_dir() {
            add("rofi", "Lee la paleta compartida de Aspire", None);
        }
        if config.join("mango").is_dir() {
            add("mango", "Colores de ventanas", None);
        }
    }
    let custom = custom_targets()?;
    for output in theme_engine::template_outputs()? {
        if output == "rio.toml" {
            continue;
        }
        if custom.iter().any(|(name, _)| *name == output) {
            continue;
        }
        let id = match output.as_str() {
            "nvim-palette.lua" | "nvim-colorscheme.lua" => "neovim",
            "colors.rasi" => "rofi",
            "colors.css" => "waybar",
            "gtk.css" => "gtk",
            "fuzzel.ini" => "fuzzel",
            "cava-theme" => "cava",
            _ => &output,
        };
        add(id, &format!("Plantilla · {output}"), None);
    }
    if let Ok(hooks) = crate::reload::configured_targets() {
        for id in hooks.keys() {
            if id != "footclient" {
                add(id, "Recarga configurada en Aspire", None);
            }
        }
    }
    let mut targets: Vec<_> = targets.into_values().collect();
    targets.sort_by_key(|target| match target.id.as_str() {
        "rofi" => 0,
        "kitty" => 1,
        _ => 2,
    });
    Ok(targets)
}

pub fn custom_targets() -> Result<Vec<(String, bool)>> {
    let dir = custom_template_dir()?;
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error).with_context(|| format!("no se pudo leer {}", dir.display()))
        }
    };
    let settings = ColorSettings::load()?;
    let mut targets = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            if let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_suffix(".tpl"))
            {
                targets.push((
                    name.into(),
                    !settings.disabled_custom_templates.contains(name),
                ));
            }
        }
    }
    targets.sort_unstable();
    Ok(targets)
}

pub fn import(path: &Path) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".tpl"))
        .context("El archivo debe llamarse salida.ext.tpl")?;
    let mut contents = String::new();
    fs::File::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_string(&mut contents)?;
    if contents.len() > 1024 * 1024 {
        bail!("La plantilla supera 1 MiB");
    }
    theme_engine::validate_custom_template(name, &contents)?;
    let _lock = ColorSettings::lock()?;
    if ApplicationTargets::NAMES.contains(&name)
        || theme_engine::template_outputs()?
            .iter()
            .any(|output| output == name)
    {
        bail!("Ya existe un destino de Aspire para {name}");
    }
    let dir = custom_template_dir()?;
    fs::create_dir_all(&dir)?;
    let temp = dir.join(format!(
        ".import-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        fs::hard_link(&temp, dir.join(format!("{name}.tpl")))?;
        Ok(())
    })();
    let _ = fs::remove_file(&temp);
    result
}

pub fn set_custom(name: &str, enabled: bool) -> Result<()> {
    let _lock = ColorSettings::lock()?;
    if !custom_targets()?.iter().any(|(target, _)| target == name) {
        bail!("No existe el destino {name}");
    }
    let mut settings = ColorSettings::load()?;
    if enabled {
        settings.disabled_custom_templates.remove(name);
    } else {
        settings.disabled_custom_templates.insert(name.into());
    }
    settings.save()
}
