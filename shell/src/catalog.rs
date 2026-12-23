// Plantillas incluidas (#31): proporcionan colores de la paleta a aplicaciones que recolor no gestiona directamente. Los archivos están en
// config/templates e integrados en el binario; no hace falta conexión de red ni se descarga código de terceros. «Añadir» copia la plantilla
// a ~/.config/aspire-shell/templates; después se puede activar, editar manualmente o regenerar como cualquier plantilla propia.
// La plantilla solo escribe su archivo junto a la configuración de la aplicación; para habilitarla basta una línea en su configuración
// (`hint`), que Aspire no modifica.

/// (nombre del archivo de plantilla, aplicación, línea que se añade a su configuración y contenido)
pub const ALL: &[(&str, &str, &str, &str)] = &[
    ("ghostty", "Ghostty", "theme = aspire-shell", include_str!("../../config/templates/ghostty")),
    ("alacritty", "Alacritty", "import = [\"~/.config/alacritty/aspire-shell.toml\"]", include_str!("../../config/templates/alacritty")),
    ("wezterm", "WezTerm", "config.color_scheme = \"aspire\"", include_str!("../../config/templates/wezterm")),
    ("helix", "Helix", "theme = \"aspire\"", include_str!("../../config/templates/helix")),
    ("neovim", "Neovim", ":colorscheme aspire", include_str!("../../config/templates/neovim")),
    ("zathura", "zathura", "include aspire", include_str!("../../config/templates/zathura")),
    ("tmux", "tmux", "source-file ~/.config/tmux/aspire.conf", include_str!("../../config/templates/tmux")),
    ("fuzzel", "fuzzel", "include=~/.config/fuzzel/aspire.ini", include_str!("../../config/templates/fuzzel")),
    ("vesktop", "Vesktop", "themes → aspire.theme.css", include_str!("../../config/templates/vesktop")),
    ("equibop", "Equibop", "themes → aspire.theme.css", include_str!("../../config/templates/equibop")),
    ("yazi", "Yazi", "theme.toml", include_str!("../../config/templates/yazi")),
    ("zed", "Zed", "settings.json: \"theme\": \"Aspire Shell\"", include_str!("../../config/templates/zed")),
];

pub fn dir() -> std::path::PathBuf {
    crate::config::config_dir().join("aspire-shell/templates")
}

/// Copia la plantilla sin sobrescribir un archivo propio con el mismo nombre.
pub fn add(i: usize) -> bool {
    let Some((file, _, _, body)) = ALL.get(i) else { return false };
    let p = dir().join(file);
    if p.exists() {
        return false;
    }
    let _ = std::fs::create_dir_all(dir());
    crate::config::write_atomic(&p, body).is_ok()
}

#[cfg(test)]
mod tests {
    /// Comprueba que cada plantilla indique dónde escribir, use una ruta bajo ~/.config y obtenga los colores solo de la paleta.
    #[test]
    fn every_template_is_complete() {
        let known = ["accent", "appearance", "bg", "border", "bright", "codeBg", "deep", "dim", "glow", "ok", "onAccent", "panel", "selection", "surface", "surfaceHi", "text", "textDim", "textFaint", "textHi", "warn"];
        for (file, _, hint, body) in super::ALL {
            assert!(!hint.is_empty(), "{file}");
            let out = body.lines().find_map(|l| l.split_once("aspire-output:").map(|(_, r)| r.trim())).unwrap_or("");
            assert!(out.starts_with("~/.config/"), "{file}: {out}");
            let mut rest = *body;
            while let Some(i) = rest.find("{{") {
                let tail = &rest[i + 2..];
                let end = tail.find("}}").unwrap_or(0);
                let key = tail[..end].trim().split('.').next().unwrap_or("");
                let ansi = key.strip_prefix("color").and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| n < 16);
                assert!(known.contains(&key) || ansi, "{file}: {{{{{key}}}}}");
                rest = &tail[end..];
            }
        }
    }

    #[test]
    fn yazi_current_row_uses_aspire_selection_colors() {
        let body = super::ALL.iter().find(|t| t.0 == "yazi").unwrap().3;
        assert!(body.contains("overall = { bg = \"{{bg}}\" }"));
        assert!(body.contains("current = { fg = \"{{textHi}}\", bg = \"{{selection}}\", bold = true }"));
    }

    #[test]
    fn neovim_semantic_hues_use_the_terminal_ansi_slots() {
        let body = super::ALL.iter().find(|t| t.0 == "neovim").unwrap().3;
        assert!(body.contains("blue = \"{{color4}}\", magenta = \"{{color5}}\", cyan = \"{{color6}}\""));
    }

    #[test]
    fn zed_theme_renders_as_valid_json_with_shell_ansi_colors() {
        let body = super::ALL.iter().find(|t| t.0 == "zed").unwrap().3;
        let mut rendered = body.lines().filter(|line| !line.contains("aspire-output:")).collect::<Vec<_>>().join("\n");
        for key in ["appearance", "bg", "border", "accent", "selection", "surface", "panel", "text", "textDim", "textFaint", "textHi", "surfaceHi"] {
            rendered = rendered.replace(&format!("{{{{{key}}}}}"), if key == "appearance" { "dark" } else { "#123456" });
        }
        for i in 0..16 {
            rendered = rendered.replace(&format!("{{{{color{i}}}}}"), &format!("#{:06x}", i + 1));
        }
        let theme: serde_json::Value = serde_json::from_str(&rendered).expect("rendered Zed theme must be valid JSON");
        assert_eq!(theme["themes"][0]["appearance"], "dark");
        assert_eq!(theme["themes"][0]["style"]["terminal.ansi.blue"], "#000005");
        assert_eq!(theme["themes"][0]["style"]["terminal.ansi.bright_blue"], "#00000d");
        assert_eq!(theme["themes"][0]["style"]["syntax"]["function"]["color"], "#000005");
    }
}
