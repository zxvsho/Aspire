use crate::config::Settings;

pub struct Trace {
    pub what: String,
    pub path: String,
    pub how: String,
}

fn app_path(id: &str) -> Option<&'static str> {
    Some(match id {
        "gtk" => "~/.config/gtk-3.0, ~/.config/gtk-4.0, gsettings",
        "qt" => "~/.config/qt6ct, ~/.config/kdeglobals",
        "kitty" => "~/.config/kitty",
        "vscode" => "~/.vscode/extensions",
        "zed" => "~/.config/zed/themes",
        "btop" => "~/.config/btop",
        "firefox" => "…/chrome/userChrome.css, user.js",
        "mangohud" => "~/.config/MangoHud",
        "foot" => "~/.config/foot",
        "alacritty" => "~/.config/alacritty",
        "ghostty" => "~/.config/ghostty",
        "cava" => "~/.config/cava/config",
        "starship" => "~/.config/starship.toml",
        "omp" => "~/.config/ohmyposh/aspire-dinamico.omp.json",
        "yazi" => "~/.config/yazi/theme.toml",
        "htop" => "~/.config/htop/htoprc",
        _ => return None,
    })
}

pub fn traces(settings: &Settings) -> Vec<Trace> {
    let mut traces = Vec::new();
    for (id, name, how) in crate::config::THEME_APPS.iter().filter(|app| settings.theme_enabled(app.0)) {
        let Some(path) = app_path(id) else { continue };
        traces.push(Trace { what: crate::i18n::tr(name).to_string(), path: path.into(), how: crate::i18n::tr(how).to_string() });
    }
    if settings.cursor != "system" {
        traces.push(Trace { what: crate::tf!("курсор", "cursor", "cursor"), path: "~/.local/share/icons/default".into(), how: settings.cursor.clone() });
    }
    if let Some(path) = crate::agents::managed_portals_path() {
        traces.push(Trace {
            what: crate::tf!("порталы", "portals", "portais"),
            path: aspire_px::paths::pretty(&path),
            how: crate::tf!("файл целиком; Aspire удалит только без ручных правок", "whole file; Aspire removes it only if unchanged", "arquivo inteiro; Aspire só o remove se não foi alterado"),
        });
    }
    traces
}

pub fn off() -> Result<String, String> {
    crate::backups::make("manual", "outside off", u32::MAX as usize).map_err(|error| error.to_string())?;
    let old = Settings::load();
    crate::agents::release_portals(&old)?;
    let mut settings = old.clone();
    settings.theme_apps.clear();
    settings.cursor = "system".into();
    settings.manage_portals = false;
    if let Err(error) = settings.save_preserving_unknown() {
        crate::agents::write_portals(&old);
        return Err(error.to_string());
    }
    crate::recolor_apps::revert(&crate::recolor::Cx::new()).map_err(|error| error.to_string())?;
    Ok(crate::tf!("внешние настройки освобождены; Aspire сохранил копию", "outside integrations released; Aspire saved a backup", "integrações externas liberadas; Aspire salvou uma cópia"))
}

pub fn cli(style: &crate::cmd::Sty, args: &[&str]) -> i32 {
    match args {
        [] | ["list"] => {
            let traces = traces(&Settings::load());
            style.section(&crate::tf!("Aspire вне своих папок", "Aspire outside its own folders", "Aspire fora das próprias pastas"));
            if traces.is_empty() {
                println!("   {}", style.dim(&crate::tf!("нет внешних изменений под управлением Aspire", "no managed outside changes", "nenhuma alteração externa gerenciada")));
            }
            for trace in traces {
                println!("   {:<14} {}  {}", trace.what, trace.path, style.dim(&trace.how));
            }
            println!("\n   {}\n", style.dim(&crate::tf!("освободить с копией: aspire-shell outside off", "to release them after a backup: aspire-shell outside off", "para liberar após uma cópia: aspire-shell outside off")));
            0
        }
        ["off"] => match off() {
            Ok(message) => {
                println!(" {} {message}", style.ok("✓"));
                0
            }
            Err(error) => {
                eprintln!(" {} {error}", style.bad("✕"));
                1
            }
        },
        _ => {
            eprintln!(" {}", style.bad("aspire-shell outside [list | off]"));
            2
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_recolored_app_has_a_listed_path() {
        for (id, ..) in crate::config::THEME_APPS {
            assert!(super::app_path(id).is_some(), "{id}: missing external path");
        }
    }
}