use crate::color_settings::ColorSettings;
use crate::theme_engine::{Palette, Rgb};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

pub fn apply(palette: &Palette) -> Result<()> {
    let targets = ColorSettings::load()?.applications;
    let home = dirs::home_dir().context("no se pudo obtener HOME")?;
    let zed = home.join(".config/zed");
    let vscode = home.join(".config/Code/User");
    if targets.zed && zed.is_dir() {
        apply_zed(&zed.join("settings.json"), palette)?;
    }
    if targets.vscode && vscode.is_dir() {
        apply_vscode(&vscode.join("settings.json"), palette)?;
    }
    Ok(())
}

fn apply_zed(path: &Path, palette: &Palette) -> Result<()> {
    let mut settings = read_json(path)?;
    let names = zed_theme_names(&settings);
    let overrides = settings
        .as_object_mut()
        .context("la configuración de Zed debe ser un objeto JSON")?
        .entry("theme_overrides")
        .or_insert_with(|| Value::Object(Map::new()));
    let overrides = overrides
        .as_object_mut()
        .context("theme_overrides de Zed debe ser un objeto JSON")?;
    let style = zed_overrides(palette);
    for name in names {
        let current = overrides
            .entry(name)
            .or_insert_with(|| Value::Object(Map::new()));
        let current = current
            .as_object_mut()
            .context("cada theme_overrides de Zed debe ser un objeto JSON")?;
        current.extend(style.clone());
    }
    write_json(path, &settings)
}

fn zed_theme_names(settings: &Value) -> Vec<String> {
    match settings.get("theme") {
        Some(Value::String(name)) => vec![name.clone()],
        Some(Value::Object(themes)) => ["dark", "light"]
            .into_iter()
            .filter_map(|variant| themes.get(variant)?.as_str().map(str::to_owned))
            .collect(),
        _ => vec!["One Dark".to_string(), "One Light".to_string()],
    }
}

fn zed_overrides(palette: &Palette) -> Map<String, Value> {
    let colors = [
        ("border", palette.background_alt),
        ("border.variant", palette.background_alt),
        ("border.focused", palette.focus),
        ("border.selected", palette.selected),
        ("surface.background", palette.background_alt),
        ("background", palette.background),
        ("element.background", palette.background_alt),
        ("element.hover", palette.background_alt),
        ("element.active", palette.selected),
        ("element.selected", palette.selected),
        ("text", palette.foreground),
        (
            "text.muted",
            palette.ansi[8].unwrap_or(palette.background_alt),
        ),
        ("text.accent", palette.selected),
        ("icon", palette.foreground),
        ("icon.accent", palette.selected),
        ("status_bar.background", palette.background_alt),
        ("title_bar.background", palette.background),
        ("toolbar.background", palette.background_alt),
        ("tab_bar.background", palette.background_alt),
        ("tab.inactive_background", palette.background_alt),
        ("tab.active_background", palette.background),
        ("panel.background", palette.background_alt),
        ("editor.foreground", palette.foreground),
        ("editor.background", palette.background),
        ("editor.gutter.background", palette.background),
        ("editor.active_line.background", palette.background_alt),
        ("terminal.background", palette.background),
        ("terminal.foreground", palette.foreground),
        ("terminal.ansi.black", ansi(palette, 0)),
        ("terminal.ansi.red", ansi(palette, 1)),
        ("terminal.ansi.green", ansi(palette, 2)),
        ("terminal.ansi.yellow", ansi(palette, 3)),
        ("terminal.ansi.blue", ansi(palette, 4)),
        ("terminal.ansi.magenta", ansi(palette, 5)),
        ("terminal.ansi.cyan", ansi(palette, 6)),
        ("terminal.ansi.white", ansi(palette, 7)),
        ("terminal.ansi.bright_black", ansi(palette, 8)),
        ("terminal.ansi.bright_red", ansi(palette, 9)),
        ("terminal.ansi.bright_green", ansi(palette, 10)),
        ("terminal.ansi.bright_yellow", ansi(palette, 11)),
        ("terminal.ansi.bright_blue", ansi(palette, 12)),
        ("terminal.ansi.bright_magenta", ansi(palette, 13)),
        ("terminal.ansi.bright_cyan", ansi(palette, 14)),
        ("terminal.ansi.bright_white", ansi(palette, 15)),
    ];
    colors
        .into_iter()
        .map(|(key, value)| (key.to_string(), Value::String(hex_opaque(value))))
        .collect()
}

fn apply_vscode(path: &Path, palette: &Palette) -> Result<()> {
    let mut settings = read_json(path)?;
    let root = settings
        .as_object_mut()
        .context("la configuración de VS Code debe ser un objeto JSON")?;
    let customizations = root
        .entry("workbench.colorCustomizations")
        .or_insert_with(|| Value::Object(Map::new()));
    let customizations = customizations
        .as_object_mut()
        .context("workbench.colorCustomizations debe ser un objeto JSON")?;
    customizations.extend(vscode_overrides(palette));
    write_json(path, &settings)
}

fn vscode_overrides(palette: &Palette) -> Map<String, Value> {
    let mut colors = [
        ("foreground", palette.foreground),
        ("focusBorder", palette.focus),
        ("editor.background", palette.background),
        ("editor.foreground", palette.foreground),
        ("editor.selectionBackground", palette.selected),
        ("editor.lineHighlightBackground", palette.background_alt),
        ("editorGutter.background", palette.background),
        ("sideBar.background", palette.background_alt),
        ("sideBar.foreground", palette.foreground),
        ("activityBar.background", palette.background),
        ("activityBar.foreground", palette.foreground),
        ("statusBar.background", palette.selected),
        ("statusBar.foreground", palette.selectedtext),
        ("titleBar.activeBackground", palette.background_alt),
        ("titleBar.activeForeground", palette.foreground),
        ("tab.activeBackground", palette.background),
        ("tab.activeForeground", palette.foreground),
        ("tab.inactiveBackground", palette.background_alt),
        (
            "tab.inactiveForeground",
            palette.ansi[8].unwrap_or(palette.foreground),
        ),
        ("terminal.background", palette.background),
        ("terminal.foreground", palette.foreground),
        ("window.activeBorder", palette.focus),
        ("window.inactiveBorder", palette.background_alt),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), Value::String(hex(value))))
    .collect::<Map<_, _>>();
    for (index, key) in [
        "terminal.ansiBlack",
        "terminal.ansiRed",
        "terminal.ansiGreen",
        "terminal.ansiYellow",
        "terminal.ansiBlue",
        "terminal.ansiMagenta",
        "terminal.ansiCyan",
        "terminal.ansiWhite",
        "terminal.ansiBrightBlack",
        "terminal.ansiBrightRed",
        "terminal.ansiBrightGreen",
        "terminal.ansiBrightYellow",
        "terminal.ansiBrightBlue",
        "terminal.ansiBrightMagenta",
        "terminal.ansiBrightCyan",
        "terminal.ansiBrightWhite",
    ]
    .into_iter()
    .enumerate()
    {
        colors.insert(key.to_string(), Value::String(hex(ansi(palette, index))));
    }
    colors
}

fn ansi(palette: &Palette, index: usize) -> Rgb {
    palette.ansi[index].unwrap_or(match index {
        0 | 8 => palette.background,
        1 | 9 => palette.urgent,
        2 | 10 => palette.active,
        3 | 11 => palette.selected,
        4 | 12 => palette.focus,
        5 | 13 => palette.selected,
        6 | 14 => palette.active,
        _ => palette.foreground,
    })
}

fn hex(color: Rgb) -> String {
    format!("#{}", color.hex())
}

fn hex_opaque(color: Rgb) -> String {
    format!("#{}ff", color.hex())
}

fn read_json(path: &Path) -> Result<Value> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .with_context(|| format!("JSON inválido en {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Value::Object(Map::new())),
        Err(error) => Err(error).with_context(|| format!("no se pudo leer {}", path.display())),
    }
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    let path = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => std::fs::canonicalize(path)
            .with_context(|| format!("no se pudo resolver el enlace {}", path.display()))?,
        Ok(_) => path.to_path_buf(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => path.to_path_buf(),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("no se pudo inspeccionar {}", path.display()))
        }
    };
    let parent = path
        .parent()
        .with_context(|| format!("ruta sin directorio padre: {}", path.display()))?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("no se pudo crear {}", parent.display()))?;
    let temporary = PathBuf::from(format!(
        "{}.tmp-{}-{}",
        path.display(),
        std::process::id(),
        TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let bytes = serde_json::to_vec_pretty(value).context("no se pudo serializar JSON")?;
        std::fs::write(&temporary, bytes)
            .with_context(|| format!("no se pudo escribir {}", temporary.display()))?;
        std::fs::rename(&temporary, &path)
            .with_context(|| format!("no se pudo publicar {}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn sample_palette() -> Palette {
        Palette {
            background: Rgb { r: 1, g: 2, b: 3 },
            background_alt: Rgb { r: 4, g: 5, b: 6 },
            foreground: Rgb { r: 7, g: 8, b: 9 },
            selected: Rgb {
                r: 10,
                g: 11,
                b: 12,
            },
            selectedtext: Rgb {
                r: 13,
                g: 14,
                b: 15,
            },
            active: Rgb {
                r: 16,
                g: 17,
                b: 18,
            },
            urgent: Rgb {
                r: 19,
                g: 20,
                b: 21,
            },
            focus: Rgb {
                r: 22,
                g: 23,
                b: 24,
            },
            ansi: [None; 16],
        }
    }

    fn test_directory() -> PathBuf {
        std::env::temp_dir().join(format!(
            "aspire-editor-target-test-{}-{}",
            std::process::id(),
            TEST_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn zed_overrides_preserve_theme_names_and_unrelated_settings() {
        let mut settings = serde_json::json!({
            "theme": { "mode": "dark", "dark": "Gruvbox Dark", "light": "Gruvbox Light" },
            "telemetry": false
        });
        let names = zed_theme_names(&settings);
        let new_style = zed_overrides(&sample_palette());
        let root = settings.as_object_mut().unwrap();
        let theme_overrides = root
            .entry("theme_overrides")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .unwrap();
        for name in names {
            theme_overrides.insert(name, Value::Object(new_style.clone()));
        }
        assert_eq!(settings["theme"]["dark"], "Gruvbox Dark");
        assert_eq!(settings["telemetry"], false);
        assert_eq!(
            settings["theme_overrides"]["Gruvbox Dark"]["editor.background"],
            "#010203ff"
        );
        assert!(settings["theme_overrides"].get("Gruvbox Light").is_some());
    }

    #[test]
    fn vscode_colors_merge_without_discarding_customizations() {
        let mut customizations = Map::from_iter([(
            "editorCursor.foreground".to_string(),
            Value::String("#ffffff".to_string()),
        )]);
        customizations.extend(vscode_overrides(&sample_palette()));
        assert_eq!(customizations["editorCursor.foreground"], "#ffffff");
        assert_eq!(customizations["editor.background"], "#010203");
        assert_eq!(customizations["terminal.ansiBrightWhite"], "#070809");
    }

    #[test]
    fn applies_editor_settings_atomically_and_preserves_unrelated_values() {
        let directory = test_directory();
        let zed = directory.join("zed/settings.json");
        let vscode = directory.join("vscode/settings.json");
        std::fs::create_dir_all(zed.parent().unwrap()).unwrap();
        std::fs::create_dir_all(vscode.parent().unwrap()).unwrap();
        std::fs::write(&zed, r#"{"theme":"Gruvbox Dark","telemetry":false}"#).unwrap();
        std::fs::write(
            &vscode,
            r##"{"editor.fontSize":14,"workbench.colorCustomizations":{"editorCursor.foreground":"#ffffff"}}"##,
        )
        .unwrap();

        apply_zed(&zed, &sample_palette()).unwrap();
        apply_vscode(&vscode, &sample_palette()).unwrap();

        let zed_settings = read_json(&zed).unwrap();
        assert_eq!(zed_settings["telemetry"], false);
        assert_eq!(
            zed_settings["theme_overrides"]["Gruvbox Dark"]["editor.background"],
            "#010203ff"
        );
        let vscode_settings = read_json(&vscode).unwrap();
        assert_eq!(vscode_settings["editor.fontSize"], 14);
        assert_eq!(
            vscode_settings["workbench.colorCustomizations"]["editorCursor.foreground"],
            "#ffffff"
        );
        assert_eq!(
            vscode_settings["workbench.colorCustomizations"]["editor.background"],
            "#010203"
        );

        std::fs::remove_dir_all(directory).unwrap();
    }
}
