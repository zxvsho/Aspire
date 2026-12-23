// `aspire-shell doctor` y `aspire-shell status` muestran qué está instalado y qué funciona. La shell no falla si faltan programas externos;
// simplemente desactiva las funciones que dependen de ellos. doctor explica cuáles y por qué.
// Para servicios D-Bus comprueba qué proceso posee el nombre (por PID), no si hay un paquete instalado.
// i18n: inline pairs

use aspire_px::paths::pids;
use crate::cmd::Sty;

/// Programa → función (RU, EN); true indica que la función principal no puede operar sin ella.
const DEPS: &[(&str, &str, &str, bool)] = &[
    ("setsid", "запуск программ", "launching programs", true),
    ("grim", "скриншоты, шторка", "screenshots, the curtain", false),
    ("wl-copy", "буфер обмена", "clipboard", false),
    ("wl-paste", "буфер обмена", "clipboard", false),
    ("gio", "сеть и съёмные носители в файлах (gvfs)", "network shares and removable media in files (gvfs)", false),
    ("cliphist", "история буфера", "clipboard history", false),
    ("pactl", "звук", "sound", false),
    ("parec", "визуализатор музыки", "music visualizer", false),
    ("playerctl", "музыка в баре", "music in the bar", false),
    ("iwctl", "Wi-Fi (iwd)", "Wi-Fi (iwd)", false),
    ("brightnessctl", "яркость без logind", "brightness without logind", false),
    ("ddcutil", "яркость внешних мониторов (DDC/CI)", "brightness of external monitors (DDC/CI)", false),
    ("fc-match", "шрифты", "fonts", false),
    ("curl", "обложки музыки из сети", "album covers from the web", false),
    ("xdg-open", "открыть файл настроек", "opening the settings file", false),
    ("ffmpegthumbnailer", "миниатюры видео в файлах", "video thumbnails in files", false),
    ("bsdtar", "архивы в файлах", "archives in files", false),
    ("udisksctl", "флешки и диски", "USB drives", false),
    ("git", "обновления", "updates", false),
    ("wlsunset", "ночной свет", "night light", false),
    ("tesseract", "текст со скриншота", "text from screenshots", false),
    ("zbarimg", "QR-коды со скриншота", "QR codes from screenshots", false),
    ("cargo", "сборка обновлений", "building updates", false),
    ("ssh-keygen", "проверка подписи выпусков", "release signature check", false),
];

pub fn which(c: &str) -> bool {
    aspire_px::paths::find_exe(c).is_some()
}

/// Identifica la shell activa: aspire-shell (o aspire) sin argumentos o con `run`. Otras órdenes CLI, como `aspire-shell update apply`,
/// también ejecutan aspire-shell, pero no cuentan como instancia de la shell.
fn shell_pids() -> Vec<u32> {
    let Ok(rd) = std::fs::read_dir("/proc") else { return vec![] };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let parts: Vec<String> = c.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).collect();
            let exe = parts.first().map(|f| f.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_default();
            (exe == "aspire-shell" || exe == "aspire") && (parts.len() == 1 || (parts.len() == 2 && parts[1] == "run"))
        })
        .collect()
}

fn pss_mb(pid: u32) -> f32 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok().and_then(|t| crate::sys::kv_num(&t, "Pss:")).map(|k| k as f32 / 1024.0).unwrap_or(0.0)
}

/// Devuelve el nombre del proceso que posee el nombre en el bus, o None.
fn owner(c: &zbus::blocking::Connection, name: &str) -> Option<String> {
    let p = zbus::blocking::fdo::DBusProxy::new(c).ok()?;
    let n = zbus::names::BusName::try_from(name).ok()?;
    let o = p.get_name_owner(n.clone()).ok()?;
    let pid = p.get_connection_unix_process_id(zbus::names::BusName::from(o)).ok();
    // El nombre del proceso en comm se trunca a 15 caracteres («xdg-desktop-por»); en ese caso lo obtiene de la ruta para procesos propios
    // o de argv[0] si comm es su prefijo (no siempre se puede leer el ejecutable de procesos del sistema).
    let prog = |pid: u32| {
        let base = |s: &str| std::path::Path::new(s).file_name().map(|n| n.to_string_lossy().to_string());
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())?;
        if comm.len() < 15 {
            return Some(comm);
        }
        let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| base(&p.to_string_lossy()));
        let arg0 = std::fs::read(format!("/proc/{pid}/cmdline")).ok().and_then(|c| c.split(|b| *b == 0).next().and_then(|a| base(&String::from_utf8_lossy(a))));
        exe.or(arg0).filter(|n| n.starts_with(&comm)).or(Some(comm))
    };
    Some(pid.and_then(prog).unwrap_or_else(|| "?".into()))
}
fn activatable(c: &zbus::blocking::Connection, name: &str) -> bool {
    zbus::blocking::fdo::DBusProxy::new(c).ok().and_then(|p| p.list_activatable_names().ok()).map(|l| l.iter().any(|n| n.as_str() == name)).unwrap_or(false)
}

fn line(y: &Sty, mark: &str, what: &str, note: &str) {
    let pad = if note.is_empty() { 0 } else { 22usize.saturating_sub(what.chars().count()).max(1) };
    println!("   {mark} {}{}{}", what, " ".repeat(pad), y.dim(note));
}

/// Comprueba la pantalla de inicio: instalación de aspire-greet, si greetd es el gestor de inicio, si recibe la apariencia de la shell
/// y el resultado del último inicio (greet-session lo guarda en /var/lib/aspire-greet/log).
fn login(y: &Sty) {
    let greet = crate::login::installed();
    if !greet && !std::path::Path::new("/usr/share/sddm/themes/aspire").exists() {
        return;
    }
    y.section(&crate::tf!("экран входа", "login screen", "tela de login"));
    if !greet {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("тема aspire до 2.6; свой экран входа: aspire-shell setup", "the aspire-shell theme of before 2.6; our own login screen: aspire-shell setup", "o tema aspire de antes da 2.6; nossa própria tela de login: aspire-shell setup"));
        return;
    }
    line(y, &y.ok("✓"), "aspire-greet", &crate::login::greet_bin().map(|p| p.display().to_string()).unwrap_or_default());
    match crate::login::dm() {
        Some(false) => line(y, &y.warn("·"), "greetd", &crate::tf!("не менеджер входа: aspire-shell setup", "not the login manager: aspire-shell setup", "não é o gerenciador de login: aspire-shell setup")),
        _ => line(y, &y.ok("✓"), "greetd", &crate::tf!("менеджер входа", "the login manager", "o gerenciador de login")),
    }
    if crate::login::writable() {
        line(y, &y.ok("✓"), &crate::tf!("вид", "look", "visual"), &crate::login::dir().display().to_string());
    } else {
        line(y, &y.warn("·"), &crate::tf!("вид", "look", "visual"), &crate::tf!("папка не твоя: экран входа не идёт за шеллом", "the folder is not yours: the login screen does not follow the shell", "a pasta não é sua: a tela de login não acompanha o shell"));
    }
    let last = crate::login::last_result();
    if !last.is_empty() {
        let bad = last.split(' ').nth(2).is_some_and(|w| w == "fail" || w == "text");
        let mark = if bad { y.warn("·") } else { y.ok("✓") };
        line(y, &mark, &crate::tf!("последний запуск", "last start", "última inicialização"), &format!("{last} · aspire-shell login log"));
    }
    if let Some(cmd) = sddm_unused(&last) {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("стоит, но не нужен: убери, если им не пользуется KDE или другой стол", "installed but unused: remove it unless KDE or another desktop uses it", "instalado, mas sem uso: remova se o KDE ou outra área de trabalho não o usar"));
        println!("   {}", y.bold(&cmd));
    }
}

/// Detecta SDDM sobrante tras migrar a greetd (el instalador lo incluía hasta 2.6): el paquete existe, pero el servicio no.
/// Solo sugiere eliminarlo si greetd ya es el gestor de inicio y la nueva pantalla de inicio completó una sesión (último resultado «ok»).
/// Otros entornos como KDE deciden si lo necesitan, por eso solo muestra una sugerencia.
fn sddm_unused(last: &str) -> Option<String> {
    let ok = last.split(' ').nth(2) == Some("ok");
    if !ok || crate::login::dm() != Some(true) || !which("sddm") {
        return None;
    }
    let su = if which("sudo") || !which("doas") { "sudo" } else { "doas" };
    let rm = [
        ("pacman", "pacman -Rns sddm"),
        ("dnf", "dnf remove sddm"),
        ("apt-get", "apt autoremove --purge sddm"),
        ("zypper", "zypper remove --clean-deps sddm"),
        ("xbps-remove", "xbps-remove -R sddm"),
        ("apk", "apk del sddm"),
        ("emerge", "emerge --depclean x11-misc/sddm"),
    ];
    rm.iter().find(|(pm, _)| which(pm)).map(|(_, c)| format!("{su} {c}"))
}

/// Servicios D-Bus: (nombre, función RU, EN); `ours` indica que la shell debe poseerlo cuando el servicio está activado.
fn services(y: &Sty, problems: &mut u32) {
    let set = crate::config::Settings::load();
    y.section(&crate::tf!("службы", "services", "serviços"));
    if let Ok(c) = zbus::blocking::Connection::session() {
        for (name, ru, en, want) in [
            ("org.freedesktop.Notifications", "уведомления", "notifications", set.agent_notif.then_some("aspire-shell")),
            ("org.kde.StatusNotifierWatcher", "трей", "tray", set.agent_tray.then_some("aspire-shell")),
            ("org.freedesktop.portal.Desktop", "порталы", "portals", None),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) if want.map(|w| w == who || (w == "aspire-shell" && who == "aspire")).unwrap_or(true) => line(y, &y.ok("✓"), label, &who),
                Some(who) => line(y, &y.warn("!"), label, &crate::tf!("держит {}, а не шелл", "owned by {}, not the shell", "controlado por {}, não pelo shell", who)),
                None if want.is_none() && activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                None => {
                    *problems += 1;
                    line(y, &y.bad("✕"), label, &crate::tf!("никто не держит {}", "nobody owns {}", "ninguém controla {}", name));
                }
            }
        }
        let yp = "org.freedesktop.impl.portal.desktop.aspire";
        let run = !pids("aspire-files", "--portal").is_empty();
        if run || activatable(&c, yp) {
            line(y, &y.ok("✓"), &crate::tf!("портал aspire-files", "aspire-files portal", "portal aspire-files"), &if run { crate::tf!("работает", "running", "em execução") } else { crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda") });
        } else if !crate::proc::have("aspire-files") {
            // Aspire Files no se seleccionó durante la instalación; los diálogos de selección de archivos provienen de GTK o KDE.
            line(y, &y.dim("·"), &crate::tf!("портал aspire-files", "aspire-files portal", "portal aspire-files"), &crate::tf!("aspire-files не установлен: диалоги — от GTK/KDE", "aspire-files not installed: dialogs come from GTK/KDE", "aspire-files não instalado: diálogos do GTK/KDE"));
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &crate::tf!("портал aspire-files", "aspire-files portal", "portal aspire-files"), &crate::tf!("не установлен: install.sh (шаг «файлы»)", "not installed: install.sh (the «files» step)", "não instalado: install.sh (etapa «arquivos»)"));
        }
    } else {
        *problems += 1;
        line(y, &y.bad("✕"), &crate::tf!("сессионная шина", "session bus", "barramento de sessão"), &crate::tf!("нет", "missing", "ausente"));
    }
    if let Some(c) = crate::net::system() {
        for (name, ru, en) in [
            ("org.freedesktop.PolicyKit1", "polkit", "polkit"),
            ("net.connman.iwd", "Wi-Fi (iwd)", "Wi-Fi (iwd)"),
            ("net.hadess.PowerProfiles", "профили питания", "power profiles"),
            ("org.bluez", "bluetooth", "bluetooth"),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) => line(y, &y.ok("✓"), label, &who),
                None if activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                None => line(y, &y.dim("·"), label, &crate::tf!("нет (то, что от неё, в баре скрыто)", "absent (what needs it is hidden)", "ausente (as funções que dependem dele ficam ocultas)")),
            }
        }
    }
    if !which("aspire-agents") {
        line(y, &y.dim("·"), "aspire-agents", &crate::tf!("нет: окон пароля polkit и автоподключения нет — это часть шелла, вернёт ./install.sh", "missing: no polkit password window and no automount; it is part of the shell, ./install.sh brings it back", "ausente: sem janela de senha do polkit e sem montagem automática; faz parte do shell, o ./install.sh traz de volta"));
    }
}

pub fn run(y: &Sty) -> i32 {
    let mut problems = 0u32;
    y.section(&crate::tf!("программы", "programs", "programas"));
    let comp_bin = "mango";
    if which(comp_bin) {
        line(y, &y.ok("✓"), crate::mango::NAME, &crate::tf!("композитор", "the compositor", "o compositor"));
    } else {
        line(y, &y.warn("·"), comp_bin, &crate::tf!("не найден в PATH — композитор", "not found in PATH — compositor", "não encontrado no PATH — compositor"));
    }
    for (c, ru, en, req) in DEPS {
        let what = crate::i18n::select(ru, en);
        if which(c) {
            line(y, &y.ok("✓"), c, what);
        } else if *req {
            problems += 1;
            line(y, &y.bad("✕"), c, &crate::tf!("нужен: {}", "required: {}", "necessário: {}", what));
        } else {
            line(y, &y.warn("·"), c, &crate::tf!("нет — не будет: {}", "missing, no {}", "ausente, sem {}", what));
        }
    }
    services(y, &mut problems);
    if let Some(n) = crate::need::load() {
        y.section(&crate::tf!("не поставлено из выбранного при установке", "not installed of what the install chose", "não instalado do que a instalação escolheu"));
        line(y, &y.warn("·"), &n.what(), "");
        println!("   {}  {}", y.bold(&n.line()), y.dim("aspire-shell update need --run"));
    }
    y.section(&crate::tf!("настройки", "config", "configuração"));
    let (bad, unknown) = crate::config::Settings::problems(&crate::cli::file_json());
    if bad.is_empty() && unknown.is_empty() {
        line(y, &y.ok("✓"), "shell.json", &crate::config::settings_path().display().to_string());
    }
    for k in &bad {
        problems += 1;
        line(y, &y.bad("✕"), k, &crate::tf!("негодное значение, взято по умолчанию", "bad value, default used", "valor inválido; usando o padrão"));
    }
    for k in &unknown {
        line(y, &y.warn("·"), k, &crate::tf!("неизвестный ключ, пропущен", "unknown key, ignored", "chave desconhecida, ignorada"));
    }
    let cfg = crate::config::config_dir().join("mango/config.toml");
    if cfg.exists() {
        line(y, &y.ok("✓"), "mango", &crate::tf!("конфиг: {}", "config: {}", "configuração: {}", aspire_px::paths::pretty(&cfg)));
    } else {
        line(y, &y.warn("·"), "mango", &crate::tf!("нет ~/.config/mango/config.toml (шаблон Aspire — config/mango)", "no ~/.config/mango/config.toml (Aspire template: config/mango)", "sem ~/.config/mango/config.toml (modelo Aspire: config/mango)"));
    }
    login(y);
    if let Some(why) = crate::lite::reason() {
        let set = crate::config::Settings::load();
        y.section(&crate::tf!("машина", "machine", "máquina"));
        let note = if set.lite { crate::tf!("лёгкий режим включён", "lite mode is on", "o modo leve está ativado") } else { crate::tf!("включи лёгкий режим: aspire-shell config set lite true (настройки → вид)", "turn on lite mode: aspire-shell config set lite true (settings → look)", "ative o modo leve: aspire-shell config set lite true (configurações → visual)") };
        line(y, &if set.lite { y.ok("✓") } else { y.warn("·") }, &why, &note);
    }
    let cache = crate::clean::total();
    if cache >= 100 << 20 {
        y.section(&crate::tf!("диск", "disk", "disco"));
        line(y, &y.dim("·"), &crate::tf!("кеш сборки", "build cache", "cache de compilação"), &crate::tf!("{} — aspire-shell clean убирает (нужен только следующей сборке)", "{}: aspire-shell clean removes it (only the next build needs it)", "{}: aspire-shell clean remove (necessário apenas na próxima compilação)", crate::clean::human(cache)));
    }
    snapshots(y);
    println!("   {}", y.dim(&crate::tf!("игры: aspire-shell doctor games", "games: aspire-shell doctor games", "jogos: aspire-shell doctor games")));
    println!();
    if problems == 0 {
        println!(" {} {}\n", y.ok("✓"), crate::tf!("всё в порядке", "all good", "tudo certo"));
        0
    } else {
        println!(" {} {}\n", y.warn("!"), crate::tf!("проблем: {}", "problems: {}", "problemas: {}", problems));
        1
    }
}

pub fn status(y: &Sty) {
    y.section(&crate::tf!("работает", "running", "em execução"));
    match shell_pids().into_iter().find(|p| *p != std::process::id()) {
        Some(pid) => line(y, &y.ok("✓"), "aspire-shell", &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(pid))),
        None => line(y, &y.bad("✕"), "aspire-shell", &crate::tf!("не запущен", "not running", "fora de execução")),
    }
    match pids("aspire-files", "--portal").first() {
        Some(pid) => line(y, &y.ok("✓"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(*pid))),
        None => line(y, &y.dim("·"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
    }
    let v = std::process::Command::new("mango").arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    line(y, &y.ok("✓"), crate::mango::NAME, &v);
    if crate::wm::game_focused() {
        line(y, &y.acc("▪"), &crate::tf!("игра", "game", "jogo"), &crate::tf!("в фокусе — шелл не перезапускается", "has focus: the shell will not restart", "está em foco: o shell não será reiniciado"));
    }
    let u = crate::update::installed();
    let last = crate::update::last();
    let upd = match last {
        Some(i) if !i.err.is_empty() => y.warn(&i.err),
        Some(i) if i.available => y.acc(&crate::tf!("доступно {} (aspire-shell update)", "{} available (aspire-shell update)", "{} disponível (aspire-shell update)", i.latest)),
        Some(i) if i.reference.is_empty() => crate::tf!("выпусков ещё нет", "no releases yet", "ainda sem versões publicadas"),
        Some(_) => crate::tf!("свежее", "up to date", "atualizado"),
        None => crate::tf!("не проверялось", "never checked", "nunca verificado"),
    };
    line(y, &y.ok("✓"), &crate::tf!("версия", "version", "versão"), &format!("{}  ·  {upd}", if u.version.is_empty() { env!("CARGO_PKG_VERSION") } else { &u.version }));
}

/// Instantáneas del sistema: Aspire solo revierte sus propios binarios (`aspire-shell update rollback`). Para revertir el sistema completo
/// se usan instantáneas de btrfs (snapper o timeshift) o zfs; indica si están disponibles y cómo crearlas.
fn snapshots(y: &Sty) {
    let fs = std::process::Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if fs != "btrfs" && fs != "zfs" {
        return;
    }
    y.section(&crate::tf!("снимки системы", "system snapshots", "instantâneos do sistema"));
    let tool = ["snapper", "timeshift", "zfs"].into_iter().find(|t| which(t));
    let (mark, note) = match tool {
        Some("snapper") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo snapper create -d 'before aspire-shell update'", "before a big update: sudo snapper create -d 'before aspire-shell update'", "antes de uma atualização grande: sudo snapper create -d 'before aspire-shell update'")),
        Some("timeshift") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo timeshift --create --comments 'before aspire-shell update'", "before a big update: sudo timeshift --create --comments 'before aspire-shell update'", "antes de uma atualização grande: sudo timeshift --create --comments 'before aspire-shell update'")),
        Some(_) => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo zfs snapshot <пул>/ROOT@aspire", "before a big update: sudo zfs snapshot <pool>/ROOT@aspire", "antes de uma atualização grande: sudo zfs snapshot <pool>/ROOT@aspire")),
        None => (y.dim("·"), crate::tf!("корень на {}, но нет snapper или timeshift: систему откатить нечем", "the root is {} but there is no snapper or timeshift: nothing rolls the system back", "a raiz é {}, mas não há snapper nem timeshift: não é possível reverter o sistema", fs)),
    };
    line(y, &mark, &fs, &note);
}
