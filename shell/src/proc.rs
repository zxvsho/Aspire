// Внешние программы: запуск отвязанными (setsid), долгие дети нитей (PDEATHSIG), curl к чужим
// сайтам, окно выбора aspire-files, перекраска с пониженным приоритетом, подбор детей,
// доставшихся от образа до перезапуска.

use crate::app::App;

/// curl to external services: HTTPS only, bounded by time and response size; identifies Aspire in User-Agent.
pub fn curl(secs: u32, max: u64) -> std::process::Command {
    let mut c = std::process::Command::new("curl");
    let ua = concat!("AspireShell/", env!("CARGO_PKG_VERSION"), " (https://github.com/zxvsho/Aspire)");
    c.args(["-q", "-s", "--proto", "=https", "--proto-redir", "=https", "-A", ua, "--max-time", &secs.to_string(), "--max-filesize", &max.to_string()]);
    c
}

/// GET url?k=v&… тем же curl: значения — через --data-urlencode (пробелы, кириллица, «&»)
pub fn curl_get(secs: u32, max: u64, url: &str, q: &[(&str, String)]) -> std::process::Command {
    let mut c = curl(secs, max);
    c.args(["-G", url]);
    for (k, v) in q {
        c.arg("--data-urlencode").arg(format!("{k}={v}"));
    }
    c
}

/// долгий процесс нити шелла (playerctl -F, pactl subscribe, parec) уходит вместе с ней: при
/// падении шелла и при перезапуске (exec в том же pid уничтожает нити, их дети получают сигнал).
/// Without this, every `aspire-shell restart` and update would leave old child processes running.
pub fn owned(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::unix::process::CommandExt;
    // SAFETY: между fork и exec только prctl
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    }
}

/// исполняемый файл bin в PATH или в ~/.local/bin (туда ставит установщик): aspire-files, aspire-view и
/// aspire-play ставятся по выбору, шелл без них открывает чужими программами
pub fn have(bin: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let local = aspire_px::paths::home().join(".local/bin");
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(std::iter::once(local)).any(|d| d.join(bin).metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// terminals in order: Kitty (Aspire can recolor it), the system default, then other common terminals.
/// какие бывают. Mod+T, «>» в поиске, программы с Terminal=true и установка пакетов идут сюда (#40:
/// без kitty Mod+T молчал)
const TERMS: &[&str] = &["kitty", "xdg-terminal-exec", "foot", "alacritty", "wezterm", "ghostty", "ptyxis", "kgx", "gnome-terminal", "konsole", "xfce4-terminal", "xterm"];
pub const TERMINAL_THEME_APPS: [&str; 4] = ["kitty", "foot", "alacritty", "ghostty"];

fn configured_terminal(value: &str) -> Option<&'static str> {
    let exe = value.split_whitespace().next()?;
    let name = std::path::Path::new(exe).file_name()?.to_str()?;
    TERMS.iter().copied().find(|t| *t == name)
}

fn select_terminal(preferred: Option<&str>, available: impl Fn(&str) -> bool) -> &'static str {
    preferred
        .and_then(configured_terminal)
        .filter(|t| available(t))
        .or_else(|| TERMS.iter().copied().find(|t| available(t)))
        .unwrap_or("xterm")
}

// Preferencias de los ajustes (Ajustes → sistema → predeterminado) sin pasar Settings por todas
// partes: un índice cero significa «automático».
static TERMINAL_PREF: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static FILES_PREF: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Fija las preferencias de terminal y gestor de archivos; la llama app.rs al cargar y prefs.rs al cambiar.
pub fn set_defaults(terminal: &str, files: &str) {
    use std::sync::atomic::Ordering;
    let ti = TERMS.iter().position(|t| *t == terminal).map(|i| i + 1).unwrap_or(0);
    TERMINAL_PREF.store(ti, Ordering::Relaxed);
    FILES_PREF.store(match files {
        "system" => 2,
        _ => 0,
    }, Ordering::Relaxed);
}

pub fn set_default_editor(editor: &str) {
    if editor.is_empty() || !have("xdg-mime") {
        return;
    }
    let _ = std::process::Command::new("xdg-mime").args(["default", editor, "text/plain"]).status();
}

/// Terminales instaladas, para el selector de los ajustes.
pub fn terminals() -> Vec<&'static str> {
    TERMS.iter().copied().filter(|t| have(t)).collect()
}

fn system_default_browser() -> Option<String> {
    for (command, args) in [
        ("xdg-settings", &["get", "default-web-browser"][..]),
        ("xdg-mime", &["query", "default", "x-scheme-handler/http"][..]),
    ] {
        let Ok(output) = std::process::Command::new(command).args(args).output() else { continue };
        if !output.status.success() {
            continue;
        }
        let id = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !id.is_empty() {
            return Some(id);
        }
    }
    None
}

pub fn browser_argv(browser_id: &str, apps: &[aspire_px::icons::App]) -> Option<Vec<String>> {
    let id = browser_id.strip_suffix(".desktop").unwrap_or(browser_id);
    let app = apps.iter().find(|app| {
        app.id == id
            && app.mime.iter().any(|mime| matches!(mime.as_str(), "x-scheme-handler/http" | "x-scheme-handler/https"))
    })?;
    let argv = crate::icons::exec_argv(&app.exec);
    (!argv.is_empty()).then_some(argv)
}

pub fn open_browser(default_browser: &str) {
    let apps = aspire_px::icons::load_apps();
    let system_browser = system_default_browser().unwrap_or_default();
    let mut browser_ids = vec![default_browser.to_string(), system_browser];
    browser_ids.retain(|id| !id.trim().is_empty());
    browser_ids.dedup();
    for id in browser_ids {
        let Some(argv) = browser_argv(&id, &apps) else { continue };
        let executable = argv.first().map(String::as_str).unwrap_or_default();
        let available = if std::path::Path::new(executable).is_absolute() {
            std::path::Path::new(executable).is_file()
        } else {
            have(executable)
        };
        if available {
            App::spawn(&argv);
            return;
        }
    }
    eprintln!("aspire-shell: cannot open browser: no available default browser was found");
}

/// terminal elegida en los ajustes, $TERMINAL del compositor o, si no está disponible, la primera instalada
pub fn terminal() -> &'static str {
    use std::sync::atomic::Ordering;
    let i = TERMINAL_PREF.load(Ordering::Relaxed);
    let own = (i > 0).then(|| TERMS[i - 1].to_string());
    let preferred = own.or_else(|| std::env::var("TERMINAL").ok());
    select_terminal(preferred.as_deref(), have)
}

pub fn terminal_theme_available(bin: &str) -> bool {
    terminal_theme_available_at(bin, have(bin), &aspire_px::paths::config_dir())
}

fn terminal_theme_available_at(bin: &str, installed: bool, config: &std::path::Path) -> bool {
    TERMINAL_THEME_APPS.contains(&bin) && (installed || config.join(bin).is_dir())
}

/// команда в терминале: у каждого свой способ сказать «выполни это»
pub fn in_term(argv: Vec<String>) -> Vec<String> {
    let t = terminal();
    let mut pre = vec![t.to_string()];
    match t {
        "kitty" | "xdg-terminal-exec" | "gnome-terminal" | "ptyxis" | "kgx" => pre.push("--".into()),
        "wezterm" => pre.extend(["start".into(), "--".into()]),
        "xfce4-terminal" => pre.push("-x".into()),
        _ => pre.push("-e".into()),
    }
    pre.extend(argv);
    pre
}

fn zenity_filter(value: &str) -> Option<String> {
    let mut parts = value.splitn(3, '|');
    let name = parts.next()?.trim();
    let patterns = parts.next()?.split(';').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    (!name.is_empty() && !patterns.is_empty()).then(|| format!("{name} | {}", patterns.join(" ")))
}

fn zenity_pick_args(mode: &str, folder: &std::path::Path, args: &[&str]) -> Option<Vec<String>> {
    if !matches!(mode, "dir" | "open") {
        return None;
    }
    let mut out = vec!["--file-selection".to_string()];
    if mode == "dir" {
        out.push("--directory".into());
    }
    if folder.is_dir() {
        out.push(format!("--filename={}", folder.to_string_lossy()));
    }
    for pair in args.windows(2) {
        match pair[0] {
            "--title" => out.push(format!("--title={}", pair[1])),
            "--filter" => out.push(format!("--file-filter={}", zenity_filter(pair[1])?)),
            _ => {}
        }
    }
    Some(out)
}

pub fn files_pick_available() -> bool {
    have("aspire-files") || have("zenity")
}

/// окно выбора aspire-files с резервом на zenity: первая строка пути или None (отмена).
/// Ждёт, пока окно открыто, — только из нити; окно закрывается вместе с нитью (owned).
pub fn files_pick(mode: &str, folder: &std::path::Path, args: &[&str]) -> Option<String> {
    let mut c = if have("aspire-files") {
        let mut c = std::process::Command::new("aspire-files");
        c.args(["--pick", mode]).args(args).arg("--folder").arg(folder);
        c
    } else {
        if !have("zenity") {
            return None;
        }
        let mut c = std::process::Command::new("zenity");
        c.args(zenity_pick_args(mode, folder, args)?);
        c
    };
    owned(&mut c)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().filter(|s| !s.is_empty()).map(str::to_string))
}

/// дети, доставшиеся от образа до перезапуска: их Child остались в старых нитях, ждать их некому.
/// Список берётся до первого запуска чего-либо (все дети на этот момент — чужие) и
/// подбирается в tick, иначе каждый перезапуск оставлял зомби
static INHERITED: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn note_inherited() {
    // дети всех нитей: /proc/self/task/*/children (на старте нить одна); нет файла (ядро без
    // CONFIG_PROC_CHILDREN) — обход всего /proc
    let mut kids: Vec<i32> = vec![];
    let mut known = false;
    for t in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
        if let Ok(s) = std::fs::read_to_string(t.path().join("children")) {
            known = true;
            kids.extend(s.split_whitespace().filter_map(|p| p.parse::<i32>().ok()));
        }
    }
    if !known {
        let me = std::process::id().to_string();
        let Ok(rd) = std::fs::read_dir("/proc") else { return };
        kids = rd
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
            .filter(|p| {
                // «pid (comm) S ppid …»: comm может содержать пробелы и скобки — режем по последней «)»
                let Ok(s) = std::fs::read_to_string(format!("/proc/{p}/stat")) else { return false };
                s.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)) == Some(me.as_str())
            })
            .collect();
    }
    if let Ok(mut v) = INHERITED.lock() {
        *v = kids;
    }
}

pub(crate) fn reap_inherited() {
    let Ok(mut v) = INHERITED.lock() else { return };
    // 0 — ещё жив; pid — подобран; -1 — уже не наш
    v.retain(|&p| unsafe { libc::waitpid(p, std::ptr::null_mut(), libc::WNOHANG) } == 0);
}

/// `aspire-shell recolor`, тихо и с пониженным приоритетом: на слабой машине перекраска (обои, курсор,
/// темы программ) не должна отнимать процессор у стола
/// перекраски идут по одной: два recolor разом пишут одни файлы, и старая палитра могла лечь
/// последней (#33: cava оставалась на прошлых обоях). Каждый читает palette.json, когда дошла очередь
pub static RECOLOR: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// перекраска в очереди (RECOLOR); итог — как у status()
pub fn recolor_run(args: &[&std::ffi::OsStr]) -> bool {
    let _q = RECOLOR.lock();
    recolor().args(args).status().is_ok_and(|s| s.success())
}

pub fn recolor() -> std::process::Command {
    let mut c = std::process::Command::new(aspire_px::paths::self_exe());
    c.arg("recolor").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    gentle(&mut c);
    c
}

/// фоновая работа (перекраска, распознавание текста): nice 10 у процесса, шелл свой не меняет
pub fn gentle(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::unix::process::CommandExt;
    // SAFETY: между fork и exec только setpriority
    unsafe {
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            Ok(())
        })
    }
}

impl App {
    /// carpeta (o trash://) en el gestor elegido en ajustes (aspire-files por defecto) o en el del sistema
    pub fn open_dir(what: String) {
        use std::sync::atomic::Ordering;
        match FILES_PREF.load(Ordering::Relaxed) {
            2 => App::spawn(&["xdg-open".into(), "--".into(), what]),
            _ if have("aspire-files") => App::spawn(&["aspire-files".into(), what]),
            _ => App::spawn(&["xdg-open".into(), "--".into(), what]),
        }
    }

    // ── ejecución de programas ─────────────────────────────────────────────────────
    pub fn spawn(argv: &[String]) {
        if argv.is_empty() {
            return;
        }
        // setsid -f --: процесс отвязывается от шелла и не становится зомби
        let _ = std::process::Command::new("setsid")
            .args(["-f", "--"])
            .args(argv)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    pub fn sh(cmd: &str) {
        Self::spawn(&["sh".to_string(), "-c".to_string(), cmd.to_string()]);
    }
}

#[cfg(test)]
mod tests {
    use super::{configured_terminal, select_terminal, zenity_pick_args};

    #[test]
    fn browser_shortcut_uses_the_selected_desktop_app() {
        let app = aspire_px::icons::App {
            id: "chromium".into(),
            exec: "chromium %U".into(),
            mime: vec!["x-scheme-handler/http".into()],
            ..Default::default()
        };
        assert_eq!(super::browser_argv("chromium.desktop", std::slice::from_ref(&app)), Some(vec!["chromium".to_string()]));
        assert_eq!(super::browser_argv("", &[app]), None);
    }

    #[test]
    fn rio_is_not_a_supported_terminal_choice() {
        assert!(!super::TERMINAL_THEME_APPS.contains(&"rio"));
        assert_eq!(configured_terminal("rio"), None);
    }

    #[test]
    fn terminal_theme_controls_include_existing_config_directories() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("aspire-terminal-configs-{}-{stamp}", std::process::id()));
        for app in ["alacritty", "ghostty"] {
            std::fs::create_dir_all(dir.join(app)).unwrap();
            assert!(super::terminal_theme_available_at(app, false, &dir));
        }
        assert!(!super::terminal_theme_available_at("rio", true, &dir));
        assert!(!super::terminal_theme_available_at("wezterm", false, &dir));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn terminal_preference_is_honored_and_falls_back_when_missing() {
        assert_eq!(configured_terminal("/usr/bin/foot --server"), Some("foot"));
        assert_eq!(select_terminal(Some("foot"), |t| matches!(t, "kitty" | "foot")), "foot");
        assert_eq!(select_terminal(Some("missing"), |t| t == "kitty"), "kitty");
        assert_eq!(select_terminal(None, |_| false), "xterm");
    }

    #[test]
    fn zenity_picker_supports_directories_and_filters() {
        use std::path::Path;

        let directory = zenity_pick_args("dir", Path::new("/tmp"), &["--title", "Wallpaper folder"]).unwrap();
        assert!(directory.contains(&"--directory".into()));
        assert!(directory.contains(&"--filename=/tmp".into()));
        assert!(directory.contains(&"--title=Wallpaper folder".into()));

        let files = zenity_pick_args("open", Path::new("/tmp"), &["--filter", "Images|*.png;*.jpg|image/png;image/jpeg"]).unwrap();
        assert!(files.contains(&"--file-filter=Images | *.png *.jpg".into()));
    }
}
